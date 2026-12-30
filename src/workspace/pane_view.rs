use super::helper_doors::{Doors, PARENT_BASE, PARENT_LETTERS, TO_TAB_WIDTH};
use super::nest_rows::helpers_words;
use super::panes::Running;
use super::plugin_places::{PLACE_LETTERS, PlaceView};
use super::roster_card::{HelperCount, ROSTER_BASE, ROSTER_LETTERS};
use super::sidebar::says::Ink;
use super::*;
use crate::design;
use crate::keymap::live::{keys_or, tip_keys};
use crate::design::{Lit, Shaped, Surface as _};

/// How much of a chip in the header of a pane is drawn when the pane is narrow:
/// its words in full, a word of it cut to an ellipsis, its icon alone with a
/// tooltip, or none of it (the pane's menu has it instead).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum ChipFit {
    Hidden,
    Icon,
    Ellipsis,
    Full,
}

impl ChipFit {
    fn step_down(self) -> Option<Self> {
        match self {
            Self::Full => Some(Self::Ellipsis),
            Self::Ellipsis => Some(Self::Icon),
            Self::Icon => Some(Self::Hidden),
            Self::Hidden => None,
        }
    }
}

/// What chips a pane's header has to show, before the width of the pane is asked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct HeaderChips {
    /// How many letters the name of the pane has.
    pub heading_chars: usize,
    /// The pane is the zoomed one of a tab with more than one pane.
    pub zoomed: bool,
    /// The switch between the thread and the screen: one icon button.
    pub form: bool,
    /// The one state chip, with how many letters its words have (none when it is a dot alone); `None` when the pane has no chip.
    pub state_chars: Option<usize>,
    /// Something runs in the pane: the head has the word that says how many programs (`2 running`).
    pub running: bool,
    /// The agent does not report its state: `Some(true)` when it has a "Set up" button, `Some(false)` when it needs a restart.
    pub silence: Option<bool>,
    /// The program looks like an agent and offers to track it.
    pub suggestion: bool,
    /// The tab has more than one pane, so the header's right-hand controls include the zoom button.
    pub zoomable: bool,
    /// How many letters the folder has, which is said first on the quiet line after the name (none: 0, the pane has no folder to say).
    pub folder_chars: usize,
    /// How many letters the branch has, after the folder (none: 0).
    pub branch_chars: usize,
    /// How many letters the last sentence of the agent has, after the branch (none: 0).
    pub sentence_chars: usize,
    /// The person marked the agent as a manager: the head has its small badge, after the name.
    pub manager: bool,
    /// The name is a door (`head_name_is_door`: the list of agents, or a hand-off): a caret stands after its words and takes `NAME_CARET` of the room
    /// that the name has, which the room of its words alone does not count.
    pub door: bool,
    /// The pane shows a Thread that draws its list, so the head has the sign that opens its Find (the strip over the Thread that held only
    /// that button is gone). A Terminal's pane has none: its find is Command-F and the palette's, as it always was.
    pub find: bool,
    /// The Thread's agent was let go of while it was quiet (`asleep.rs`): the head has the quiet chip that says so and wakes it.
    pub asleep: bool,
    /// The pane is a helper that stands in a tab of its own, and its Manager is in another one: the head has the chip that says whose it is (`<arrow> <Manager>`,
    /// `helper_doors.rs`) and goes to the Manager. How many letters the Manager's name has (none: 0, the pane has no such Manager).
    pub parent_chars: usize,
    /// The pane is a helper that stands beside its Manager, in the Manager's tab: the head has the button `To tab`, which takes it out into a tab of its own.
    pub to_tab: bool,
    /// A plugin put a chip next to the title (`plugin_places.rs`): how many letters its words have (none: the head has no such chip; an icon alone is 0 letters).
    pub place_chars: Option<usize>,
    /// The buttons the person hid (`chrome_buttons`): the head counts no room for them.
    pub hidden: PaneHide,
    /// The pane can be renamed (`pane_names.rs`): with the pencil turned on (`hidden.rename_tool`) its head has the pencil.
    pub rename: bool,
    /// The pane has a terminal that can be made new (`pane_reset.rs`): with the tool turned on (`hidden.reset_tool`) its head has it.
    pub reset: bool,
    /// The pane is a Terminal Manager that has begun panes in this window: the head has the chip that says how many helpers and how many ask (`roster_card.rs`), and a press opens
    /// the list of them. How many letters its words have (none: the head has no such chip).
    pub roster_chars: Option<usize>,
    /// The Thread wears a scene that has a sound, so the head has the speaker that turns it on and off (`scene_sound_head.rs`).
    pub sound: bool,
}

/// What the person hid of the head's own buttons, as the width arithmetic and the drawing ask it (`chrome_buttons::Hidden` is what the file
/// says; the buttons of plugins are told apart by their own names and are not here). The mark, the name, the folder and the close button cannot
/// be hidden; the switch between a Thread and the agent's screen can since `build133` t5 (`pane-switch`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PaneHide {
    pub find: bool,
    pub zoom: bool,
    pub split_right: bool,
    pub split_down: bool,
    pub float: bool,
    pub switch: bool,
    /// The tools that a person turned on (`chrome_buttons::Button::opt_in`): the other way round from the rest, which say what is hidden, so a head that was not asked for them draws none.
    pub rename_tool: bool,
    pub reset_tool: bool,
}

impl PaneHide {
    pub(super) fn of(hidden: &crate::chrome_buttons::Hidden) -> PaneHide {
        PaneHide {
            find: hidden.has("chat-find-open"),
            zoom: hidden.has("pane-zoom"),
            split_right: hidden.has("pane-split-right"),
            split_down: hidden.has("pane-split-down"),
            float: hidden.has("pane-float"),
            switch: hidden.has("pane-switch"),
            rename_tool: !hidden.has("pane-rename"),
            reset_tool: !hidden.has("pane-reset"),
        }
    }
}

/// What the buttons of a pane's head do when the head is narrow: all of them are in it, or only the `...` and the close button. The close
/// button never goes behind the menu: a pane that is in the way must not take two clicks and a search through a menu to be closed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Buttons {
    Full,
    /// Only the `...` and the close button, which is the last of the head as in `Full`: zoom, split right and split down are in the menu
    /// of the `...` (see `header_menu_rows`).
    Folded,
}

/// How each chip of a pane's header is drawn at a given width.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeaderFit {
    pub zoomed: ChipFit,
    /// The switch between the thread and the screen, which is one button: `Full` or `Hidden` (the pane's menu has its row then).
    pub form: ChipFit,
    pub state: ChipFit,
    /// The word that says how many programs run in the pane (`2 running`): `Full` or `Hidden` (the pane's menu has its line then).
    pub running: ChipFit,
    pub silence: ChipFit,
    pub suggestion: ChipFit,
    /// The agent's last sentence, on the quiet line: `Full` or `Hidden` (the tile's tooltip has it then).
    pub sentence: ChipFit,
    /// The branch, on the quiet line: `Full` or `Hidden` (the tile's tooltip and the pane's menu have it then).
    pub branch: ChipFit,
    /// The folder, on the quiet line: `Full` or `Hidden`.
    pub folder: ChipFit,
    pub buttons: Buttons,
    /// The badge of a manager, after the name: `Full` (its word), `Icon` (the crown alone) or `Hidden`.
    pub manager: ChipFit,
    /// The most points the name of the pane may take before it cuts with an ellipsis, so that the close button never goes out: the room it was counted, and where the head
    /// keeps its quiet line, up to `NAME_BORROW` of the line's room beyond it.
    pub heading_max: f32,
    /// The name of the pane: `Full` (cut with an ellipsis at `heading_max` where it is long) or `Hidden` where what is left of the head holds less
    /// than three of its letters (`NAME_LETTERS_LEAST`): the head is then the tile alone before the buttons, which is what the tile and its tooltip say
    /// of the pane by themselves, and not one letter and an ellipsis.
    pub name: ChipFit,
    /// The buttons that plugins put in the head: `Full` (drawn, before the head's own) or `Hidden` (the pane's menu has a line for
    /// each instead). Hidden also when there are none.
    pub plugins: ChipFit,
    /// The sign that opens the Find of a Thread: `Full` or `Hidden` (the pane's menu has its line then, and Command-F is the key).
    pub find: ChipFit,
    /// The chip of a Thread whose agent was let go of: `Full` or `Hidden` (the tile's tooltip says it then, and the pane's menu has the line
    /// that wakes it).
    pub asleep: ChipFit,
    /// The chip that says whose helper the pane is and goes to its Manager: `Full` or `Hidden` (the pane's menu has the line `Go to <Manager>` then).
    pub parent: ChipFit,
    /// The button that takes a helper beside its Manager out into a tab: `Full` or `Hidden` (the pane's menu has `Break pane out to a tab` as it always had).
    pub to_tab: ChipFit,
    /// The chip that a plugin put next to the title: `Full` or `Hidden` (the pane's menu has a line for its command then, when it has one).
    pub place: ChipFit,
    /// The chip of a Terminal Manager's helpers (`3 helpers`, and how many ask): `Full` or `Hidden` (the pane's menu has the line that opens the list then).
    pub roster: ChipFit,
    /// The speaker of a scene that has a sound: `Full` or `Hidden` (the pane's menu has the line that does what it does then).
    pub sound: ChipFit,
}

/// What a line of the pane's menu does: the chips of the pane's header that had no room and went behind the menu, and what the
/// header does not carry at all (what runs in the pane, what its project can start).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum HeaderMenuDo {
    SwitchForm(Form),
    SetUp,
    Track(String),
    NotAnAgent(String),
    Info,
    /// Goes to the pane that began this one, which the head's chip had no room for (`helper_doors.rs`).
    GoToManager(PaneId),
    /// Opens the services of the pane's project.
    Services,
    /// Opens the programs that run in the pane.
    Processes,
    /// Opens the list of the helpers of a Terminal Manager (`roster_card.rs`), which the head's chip had no room for.
    Roster,
    /// The buttons of the head that had no room (`Buttons::Folded`): split the pane beside, split it under.
    SplitRight,
    SplitDown,
    /// Copies the session identifier of the pane: the Thread's, or the one the agent in the pane's own screen is in.
    CopySessionId(String),
    /// A button that a plugin put in the head and that had no room (`Piece::Plugins`): the plugin's command runs for this pane.
    Plugin { plugin: String, action: String },
    /// Opens the settings of the agent: omp's sheet over the Thread in the pane or over the agent's screen, and for any other agent its page in Settings
    /// (`vendors::settings_door`). (Its name is omp's, which had the first.)
    OmpSettings,
    /// Opens the Find of the Thread in the pane, as Command-F does: the line for the sign of Find that the head had no room for.
    FindInThread,
    /// Brings the agent of a Thread that sleeps back, as the chip does: the line for the chip that the head had no room for.
    Wake,
    /// Lets the agent of a Thread that is awake go now, at the person's word, as the palette's `Sleep` does (`sleep_thread`): the line of a Thread whose agent is up; where something holds, one line says what.
    Sleep,
    /// Puts the pane's number on the clipboard, as `cursio ps` prints it (`workspace/pane_number.rs`): a line every pane's menu has.
    CopyPaneNumber,
    /// Opens the list of the notices (`workspace/notices_list.rs`, build240): a line every pane's menu has, with the count of the problems that nobody has looked at.
    Notices,
    /// Puts the Thread of the pane on the clipboard as a Markdown document (`workspace/thread_export.rs`): a line of the head menu of a Thread that has had something said in it.
    CopyThreadMarkdown,
    /// Writes the Thread of the pane to a file in a place that the person chooses (`workspace/thread_export.rs`), which `Import Thread...` opens again: a line of the head menu of a Thread
    /// that has had something said in it, after the one that copies it as markdown.
    ExportThread,
    /// Writes the Thread of the pane to a file as the Markdown document that `CopyThreadMarkdown` puts on the clipboard (`workspace/thread_export.rs`): the line that follows `ExportThread`.
    ExportThreadMarkdown,
    /// Brings the `New` line of the Thread in the pane back over the work of its last turn (`workspace/thread_unread.rs`, b3289): a line of the head menu of a Thread that has work that was looked at.
    MarkThreadUnread,
    /// Starts the dev command, the tests or the build of the Task that the pane's folder is in, in a tab of their own (`workspace/tasks/run.rs`, b1720): a line of the head menu of a pane in a Task
    /// whose project has the command.
    RunTask(crate::worktree::run::Action),
    /// Ends the dev server that `RunTask` started for the pane's Task: a line of the same menu while the server is up.
    StopTaskRun,
    /// Asks for a folder to give the next Thread of the pane's agent besides its own (`workspace/add_folder.rs`, b4764): a line of the head menu of a Thread of an agent that takes them.
    AddFolder,
    /// Turns the sound of the Thread's scene on or off, as the speaker of the head does (`workspace/scene_sound_head.rs`): the line that stands in for the speaker where the head has no room.
    SceneSound,
    /// The next volume of the sound of scenes: a line of the head menu of a Thread whose scene has a sound.
    SceneVolume,
    /// Whether the steady sound of scenes plays or only the short cues: the line after the volume.
    SceneAmbience,
}

/// Keep the bot's identity separate from the part that may be shortened or omitted.
fn thread_subject<'a>(bot: Option<&crate::chat_ui::Addressee>, heading: &'a str) -> Option<&'a str> {
    match bot {
        Some(bot) if heading.trim().is_empty() || heading.trim() == bot.name.trim() => None,
        _ => Some(heading),
    }
}

fn heading_letters(bot: Option<&crate::chat_ui::Addressee>, heading: &str) -> usize {
    let subject = thread_subject(bot, heading);
    let prefix = bot.map_or(0, |bot| bot.name.chars().count() + if subject.is_some() { 3 } else { 0 });
    prefix + subject.map_or(0, |text| text.chars().count())
}

/// The name of the head menu's line for an agent's settings: omp's keeps the name that its scripts click, and the pages that read the
/// files of the other agents are `agent-settings`.
pub(super) fn settings_row_key(label: &str) -> &'static str {
    if crate::vendors::settings_door(crate::vendors::VendorId::Omp) == Some(label) { "omp-settings" } else { "agent-settings" }
}

/// The lines of the pane's menu for the buttons of the head that had no room: zoom is in the pane's menu already (`move_lines`) and the
/// close button stays in the head, so the splits are what the `...` has to add.
pub(super) fn button_rows(buttons: Buttons) -> Vec<(String, String, HeaderMenuDo, bool)> {
    match buttons {
        Buttons::Full => Vec::new(),
        Buttons::Folded => vec![
            (tr!("Split right").to_string(), "split-right".to_string(), HeaderMenuDo::SplitRight, true),
            (tr!("Split down").to_string(), "split-down".to_string(), HeaderMenuDo::SplitDown, true),
        ],
    }
}

/// The Thread's own session number: none for a pane that is in the form of the agent's own screen, and none where the Thread has not been told one
/// (`pane_session_id` is what the menu line and the palette's command give, and falls back to the screen's).
pub(super) fn chat_session_id(shows_chat: bool, log: Option<&crate::chat::ChatLog>) -> Option<String> {
    if !shows_chat {
        return None;
    }
    log.and_then(|log| log.session.as_deref())
        .map(str::trim)
        .filter(|session| !session.is_empty())
        .map(ToOwned::to_owned)
}

/// The session number that `Copy session ID` gives for a pane: the Thread's own where the pane shows one, else the session that the agent in the
/// pane's own screen is in (the one it said through its hooks, or the one the pane was started to go back to, `Terminal::session`). None where
/// nothing is known. The Thread could give its number and the screen could not (fix216, A596).
pub(super) fn pane_session_id(shows_chat: bool, terminal: &crate::terminal::Terminal) -> Option<String> {
    chat_session_id(shows_chat, terminal.chat())
        .or_else(|| terminal.session().map(str::trim).filter(|session| !session.is_empty()).map(ToOwned::to_owned))
}

/// How a pane stands, as the colour of the words of its state chip: the words are said only where the colour of the tile's dot is
/// too little.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stand {
    /// It waits for the person.
    Needs,
    Failed,
    /// It stopped at a limit of its plan, which ends by itself or which another agent gets round: said in the amber of waiting and not the red of
    /// a failure (`limit_mark`).
    Limit,
    /// It was stopped: said quietly.
    Stopped,
    /// The computer it runs on has not answered for a few seconds (`link_chip`).
    Link,
}

/// How an agent stands, from the word the header keeps for it (`working`, `waiting`, `done`, `failed`, and `stopped`, which is how a chat
/// whose last turn was stopped stands: the agent is done, and the header says it was stopped: see `ended_says`).
fn state_of_word(word: &str) -> AgentState {
    match word {
        "working" => AgentState::Working,
        "waiting" => AgentState::Waiting,
        "failed" | "limit" => AgentState::Error,
        _ => AgentState::Done,
    }
}

/// The header's word for a failure that is a limit of the agent's plan: `limit` where what the agent said when it stopped is worded as one
/// (`rail::stopped_at_limit`), and every other word as it was.
pub(super) fn limit_word<'a>(said: Option<&'a str>, message: Option<&str>) -> Option<&'a str> {
    match said {
        Some("failed") if rail::stopped_at_limit(rail::Look::Error, message) => Some("limit"),
        said => said,
    }
}

/// What the chip says where the header's word is `limit`: `Limit · back in 2h`, or `Limit` where nothing certain is said of when (`limit_mark`).
/// Every other word keeps the chip it has. `age` is how long the Thread has stood at its stop in seconds (`Terminal::status_age`), so that the chip counts down to the reset from the stop (`limit_mark::words_since`);
/// `found` is what the window knows of a Thread that it found at its stop when it took the pane up, which is counted from no moment of its own (`limit_mark::words_of`).
pub(super) fn limit_chip(said: Option<&str>, message: Option<&str>, chip: String, age: u64, found: Option<rail::LimitFound>) -> String {
    match said {
        Some("limit") => message.and_then(|said| super::limit_mark::words_of(said, crate::limits::now(), age, found)).unwrap_or(chip),
        _ => chip,
    }
}

/// How the last turn of a chat ended, when it did not end well and nothing has been said since (a message that waits has not begun a
/// turn, and while the agent works there is no end to speak of). The end of a turn is its last footer: the window's own rows that follow
/// it (the checkpoint of the turn) are not another turn.
fn ended_badly(log: &crate::chat::ChatLog) -> Option<crate::chat::How> {
    use crate::chat::{How, Item};
    if log.working.is_some() {
        return None;
    }
    let ended = log.items[log.turn_start()..].iter().rev().find_map(|item| match item {
        Item::Footer { how, .. } => Some(*how),
        _ => None,
    })?;
    (ended != How::Fine).then_some(ended)
}

/// How the header of a chat takes the word of its agent when the last turn of the chat did not end well. The feed under the header says
/// how, in its own words (the error of the turn, the line that says `Stopped`), so the header keeps the chip and no line: the line would
/// say the same words twice. An agent that is done and was stopped is `stopped`, a word of the header's own (the agent says only that it is
/// done), and only while the line of the feed that says it is out of sight (`line_in_sight`): where it can be read, `Stopped` is said once,
/// there, and the header has neither the chip nor the agent's own words for it. A failure that the feed has no turn for keeps its line,
/// which is all that tells it. Returns the word, and whether the line is kept.
fn ended_says(said: Option<&str>, ended: Option<crate::chat::How>, line_in_sight: bool) -> (Option<&str>, bool) {
    use crate::chat::How;
    match (said, ended) {
        (Some("done"), Some(How::Stopped)) if line_in_sight => (Some("done"), false),
        (Some("done"), Some(How::Stopped)) => (Some("stopped"), false),
        (Some("failed"), Some(How::Failed)) => (Some("failed"), false),
        (said, _) => (said, true),
    }
}

/// What the one chip of a pane's header says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct StateChip {
    /// How the pane stands, which is the colour of the words; none when the chip has no words.
    pub stand: Option<Stand>,
    /// The words.
    pub text: Option<String>,
}

/// The one chip of a pane's header, and only for what needs words: how the pane stands is the dot of its tile, and the chip is left to
/// a pane that waits for the person or failed (`chip` is the words every place has for it, `activity::View::chip`) and to a chat
/// whose last turn was stopped (`Stopped`), so that nothing that needs a look is left to a colour alone. A pane that works, is done or
/// is well has no chip, and one that ended says how on the line (`exited with code 1`) and by the dot of its tile. What runs in the
/// pane is not in the chip: it is a word of its own (`running_word`).
pub(super) fn state_chip(said: Option<&str>, chip: &str, broken: bool) -> Option<StateChip> {
    let (stand, text) = match said.filter(|_| !broken) {
        Some("waiting") => (Some(Stand::Needs), Some(chip.to_string())),
        Some("failed") => (Some(Stand::Failed), Some(chip.to_string())),
        Some("limit") => (Some(Stand::Limit), Some(chip.to_string())),
        // A chat whose last turn was stopped says it in a word, as one that failed does: the feed has the rest.
        Some("stopped") => (Some(Stand::Stopped), Some(tr!("Stopped").to_string())),
        _ => (None, None),
    };
    text.is_some().then_some(StateChip { stand, text })
}

/// What a pane of a computer says in its head while the computer has not answered for a few seconds. The words say what the window has
/// seen (nothing came back) and nothing of what became of typing: a key is written to the connection as it is typed, and none is kept
/// to be sent after a cut (`Session::input`, `Fate::Drop`), which is why the words do not promise that typing is kept. The chip goes
/// with the first word that comes, and nothing is resynced. It takes the place of the head's one state chip while it lasts: what the
/// agent waits for is still in the tile and its words, and the head says what is wrong with the road to it.
pub(super) const NO_ANSWER: &str = tr_const!("No answer for a few seconds");

pub(super) fn link_chip(quiet: bool, dead: bool) -> Option<StateChip> {
    (quiet && !dead).then(|| StateChip { stand: Some(Stand::Link), text: Some(tr!(NO_ANSWER).to_string()) })
}

/// What of a pane that decides whether its head says anything while nobody has the pointer on it (`AtRest::of`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Asks {
    /// The dot of the pane's tile.
    pub dot: Option<mark::Status>,
    /// How the head's chip of state says the pane stands.
    pub chip: Option<Stand>,
    /// The Thread's agent was let go of while it was quiet.
    pub asleep: bool,
    /// How many problems the list of notices has for this pane (the `...` wears a dot for them).
    pub notices: usize,
    /// The pane ended, lost its server, or is reaching it again: the quiet line says which.
    pub ended: bool,
    /// The pane's other form is on its way: the head says so.
    pub switching: bool,
    /// A menu or a card of this head is open: the pointer is on that and not on the head, and the head stays as it is.
    pub open: bool,
}

/// What a pane's head draws while the pointer is not on it. The head is a place to take the pane by and to press its buttons on, and it is drawn only
/// while it is pointed at (fix401); what is not drawn keeps its room (a card at the top of a window whose toolbar is away has none: `top_room.rs`), so nothing in the head moves when the pointer comes. The one thing that is
/// drawn at rest is what asks the person for something, so that no pane that waits for them, failed, is dead, asleep, has lost its computer or has a
/// problem in its notices is left to a pointer that has not come: its tile with the dot, its name, and the chip or the line that says it. A pane that hit
/// a limit is the exception: nothing is broken, so only its chip stays and the tile and the name are the pointer's, as a pane at work has them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct AtRest {
    /// The tile, which carries the dot, and the name.
    pub who: bool,
    /// The head's one chip of state.
    pub state: bool,
    /// The chip of a Thread that sleeps.
    pub asleep: bool,
    /// The quiet line, where its words are what became of the pane or what it waits for.
    pub words: bool,
    /// Everything else the head has (the Manager's badge, the zoom chip, a helper's door, what runs, the notes of silence and of a program that
    /// looks like an agent): none of it asks, so it is drawn at rest only where the head is held open.
    pub rest: bool,
}

impl AtRest {
    pub(super) fn of(asks: Asks) -> AtRest {
        // A pane that was stopped by the person is not asking, and neither is one that works or finished and was seen: their dots and their chips
        // are said by the tab and the rail, and the head has them with the pointer.
        let asking_dot = matches!(asks.dot, Some(mark::Status::Needs | mark::Status::Failed));
        let asking_chip = matches!(asks.chip, Some(Stand::Needs | Stand::Failed | Stand::Link));
        // Nothing is broken at a limit (`mark::Status::Limit`): what stays at rest is the one word that says it, and not the tile and the name (his A1028, the form answer `chip_only`).
        let at_a_limit = asks.chip == Some(Stand::Limit);
        AtRest {
            who: asks.open || asking_dot || asking_chip || asks.asleep || asks.notices > 0 || asks.ended || asks.switching,
            state: asks.open || asking_chip || at_a_limit,
            asleep: asks.open || asks.asleep,
            words: asks.open || asks.ended || asks.switching,
            rest: asks.open,
        }
    }
}

/// A part of the head that is drawn while the head is pointed at (`group`, the head's own band) and not while the pointer is somewhere else, or
/// that is `kept` drawn (`AtRest`). It is clear and not gone: its room is where it was and so is what a hand or a script finds by its name, so
/// the name that is picked up by and the buttons are still there to be found, and nothing moves when the pointer comes.
pub(super) fn with_head<E: Styled + InteractiveElement>(part: E, group: &SharedString, kept: bool) -> E {
    if kept { part } else { part.opacity(0.0).group_hover(group.clone(), |style| style.opacity(1.0)) }
}

/// How clear the tools of a head are while the pointer is not on it, when `pane_buttons_at_rest` is on (b3452): Rex Beta draws them faint, not gone.
const TOOLS_AT_REST: f32 = 0.35;

/// Whether the tools of a head (its buttons) rest in sight while the pointer is elsewhere: the person asked for it (`pane_buttons_at_rest`), and the head is not
/// one that is held whole already (a menu or a card of the pane is open, or `pane_head` is `always`: its buttons are drawn at full strength then) and not one that is
/// not drawn at all (`pane_head` hidden, where the pane asks nothing).
pub(super) fn tools_rest(asked: bool, held_open: bool, head_hidden: bool) -> bool {
    asked && !held_open && !head_hidden
}

/// The box that holds a head's tools, faint until the pointer is on the head (`group`, the head's own band), and whole then, as the tools that wait for the pointer
/// are (`with_head`). Their pictures wait for no group meanwhile (`controls::NO_GROUP`): it is this box that is clear and not they.
pub(super) fn tools_at_rest<E: Styled + InteractiveElement>(tools: E, group: &SharedString) -> E {
    // Two lines on purpose: the opacity of a box is how clear it is, not a colour made for a hover, and the table of hand-made hovers reads a line at a time.
    let faint = tools.opacity(TOOLS_AT_REST);
    faint.group_hover(group.clone(), |style| style.opacity(1.0))
}

/// The room round a Thread in its pane's body, as (the side, the foot) in points: the text keeps the same distance from the card's top as from its foot when the head gave its room back.
const THREAD_ROOM: (f32, f32) = (12.0, 10.0);

/// The same for a chip that another module drew: it stands in a box of its own that takes its size, in the place it had.
fn chip_with_head(chip: gpui_kit::AnyElement, group: &SharedString, kept: bool) -> gpui_kit::AnyElement {
    if kept {
        return chip;
    }
    with_head(div().flex_none().flex().items_center().child(chip), group, false).into_any_element()
}

/// A part of the head that the window test reads: GPUI's own account of whether it is drawn, given what the pointer is on (`test_support`, which
/// is a part that has an id of its own). In the app, and in any build that is not a test, it is the part and nothing more.
#[cfg(test)]
pub(super) fn seen<E: gpui_kit::TestSupportExt + gpui_kit::IntoElement + 'static>(part: E) -> gpui_kit::AnyElement {
    part.test_support().into_any_element()
}

#[cfg(not(test))]
pub(super) fn seen<E: gpui_kit::IntoElement>(part: E) -> gpui_kit::AnyElement {
    part.into_any_element()
}

/// What the tile says in its tooltip, in a line: how the pane stands and what the agent does (`activity::View::line`), what the head had
/// no room for (the folder, the branch, the agent's last sentence), the subagents at work, what runs.
pub(super) fn state_words(said: Option<&str>, folder: Option<&str>, branch: Option<&str>, helpers: usize, running: Option<&str>, sentence: Option<&str>) -> String {
    let helpers = (helpers > 0).then(|| tr_n!(helpers, "{n} subagent", "{n} subagents"));
    [said, folder, branch]
        .into_iter()
        .map(|words| words.map(str::to_string))
        .chain([helpers, running.map(str::to_string), sentence.map(str::to_string)])
        .flatten()
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

/// What became of a pane that is no longer as it was, in the words of its line: the session server went away, cannot be reached, is
/// being reached again, or the program ended with a code. A pane that is well has none. A pane of a Computer (`machine`) names the
/// Computer in the two lines about reaching it, as the banner over the pane does: a person knows the name of the Computer and has
/// never heard of the server that runs there. A pane of this Mac has no name to give and keeps the sentence about the server.
/// `waits` is why the link waits for a person (`link_wait`), when it does: the line says it in the words the list gives the Computer, so that the head, the list and the banner tell one
/// story and the person knows what to do (a login is not a cable). A link that waits and says no reason is said to be out of reach.
pub(super) fn ended_words(exited: Option<i32>, lost: bool, reconnecting: bool, waits: Option<&str>, machine: Option<&str>) -> Option<String> {
    match (exited, lost) {
        _ if lost => Some(tr!("Cursio's background server went away").to_string()),
        _ if reconnecting && waits.is_some() => Some(match (machine, waits) {
            (Some(machine), Some(why)) if !why.is_empty() => tr_f!("{machine}: {why}", machine = machine, why = why),
            (Some(machine), _) => tr_f!("{machine} cannot be reached", machine = machine),
            (None, _) => tr!("cannot reach Cursio's background server").to_string(),
        }),
        _ if reconnecting => Some(match machine {
            Some(machine) => tr_f!("Reconnecting to {machine}\u{2026}", machine = machine),
            None => tr!("reconnecting to Cursio's background server\u{2026}").to_string(),
        }),
        (Some(code), _) => Some(tr_f!("exited with code {code}", code = crate::acp::exit_words(code))),
        _ => None,
    }
}

/// How bad what became of a pane is, as the ink of its line: the one that the list gives a Computer in the same state (`Ink`; `waits` is the ink of the reason a link waits for a person,
/// from `link_wait`). What mends itself (the link is being picked up again) is a warning; what a person has to settle (a program that failed, a server that went away, a login) is danger;
/// a program that ended with no fault, and a pane that is well, keep the quiet ink of the rest of the line. The head is drawn at rest because of this line, so it is not the quietest thing in it.
pub(super) fn ended_ink(exited: Option<i32>, lost: bool, reconnecting: bool, waits: Option<Ink>) -> Option<Ink> {
    match (exited, lost) {
        _ if lost => Some(Ink::Danger),
        _ if reconnecting => Some(waits.unwrap_or(Ink::Warn)),
        (Some(code), _) if code != 0 => Some(Ink::Danger),
        _ => None,
    }
}

/// Why a link that waits for a person waits, as the list says it of the same Computer (`says`): the words, with a small first letter so that they read after the Computer's name
/// (`devbox: needs a login`), and their ink. None for a link that is up or is being mended by itself.
fn link_wait(link: &crate::session::Condition) -> Option<(String, Ink)> {
    let crate::session::Condition::Stuck { short, .. } = link else { return None };
    let said = super::sidebar::says::says(true, crate::machines::Status::Stuck(short), false, None)?;
    let mut letters = said.words.chars();
    let words = letters.next().map_or_else(String::new, |first| first.to_lowercase().chain(letters).collect());
    Some((words, said.ink))
}

/// The folder of the quiet line, less what the name says already: a shell that is called by its folder says `~` once and not twice, as the card of the pane does (`pane_card.rs`), and one
/// called `alpha` in `~/projects/alpha` says where that stands (`~/projects`), not its own name again inside the path. A folder that does not end in the name stays as it is; one that has
/// the root for its parent has nothing left to say.
pub(super) fn place_beside(name: &str, place: Option<String>) -> Option<String> {
    let place = place?;
    if let Some(words) = own_folder_in(&place) {
        return Some(words);
    }
    if place == name {
        return None;
    }
    if name.is_empty() {
        return Some(place);
    }
    match place.strip_suffix(name).and_then(|rest| rest.strip_suffix(['/', '\\'])) {
        Some("") => None,
        Some(parent) => Some(parent.to_string()),
        None => Some(place),
    }
}

/// The folder line of the head where the Thread works in the folder that Cursio made for an assistant alone (`assistants::store::is_home`): what the folder is, and not its path, which is an id
/// that means nothing to a person and ends in the name the assistant had when the folder was made, which it may not have now. The line comes as `given_folders::head_place` makes it, the
/// folder and, after ` + `, the names of the folders that were added to it, which stay. None for any other folder. The chip over the field says the same words (`chat_ui::newroom::folder_of`).
fn own_folder_in(place: &str) -> Option<String> {
    let (folder, added) = match place.split_once(" + ") {
        Some((folder, added)) => (folder, Some(added)),
        None => (place, None),
    };
    if !crate::assistants::store::is_home(folder) {
        return None;
    }
    let words = tr!("Its own folder");
    Some(match added {
        Some(added) => format!("{words} + {added}"),
        None => words.to_string(),
    })
}

/// What the quiet line of a pane's head has to say, before the width of the pane is asked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct QuietWords {
    /// Where the pane is (the folder), or what became of it.
    pub place: Option<String>,
    /// The branch of the project the pane is in.
    pub branch: Option<String>,
    /// The last thing the agent said.
    pub sentence: Option<String>,
}

/// What the agent said last, as the grey line of the head shows it: in the words a person reads it with (a stop is `Stopped`) and
/// without the marks of Markdown the answer was written with (`# Heading one` is `Heading one`). An answer with no words says nothing.
fn head_sentence(message: &str) -> Option<String> {
    let line = crate::facts::plain_line(&crate::activity::said_words(message));
    if line.is_empty() {
        return None;
    }
    // The calm head carries a short title and no sentence (`short_title`); a window that a script drives has the whole line, as it had.
    if crate::chrome_buttons::calm_window() { short_title(&line) } else { Some(line) }
}

/// The most letters of the title that the calm head shows after the folder.
const TITLE_LETTERS: usize = 36;

/// What the calm head keeps of the agent's last line: the first clause of it, and not more than `TITLE_LETTERS` letters, cut at a word with
/// an ellipsis. A line that ends in a colon announces something that is not there (`Let me look at these files:`) and says nothing, so the
/// head has none. A clause ends at a comma, a semicolon, a full stop, a question or an exclamation mark that is followed by a space, at a
/// dash with a space on each side, and at a new line; a mark inside a word (`v1.2.3`, `src/a.rs`) ends nothing, and a colon in the middle of a
/// line ends nothing either (`Done: updated the parser` is a title, `Done` is not).
pub(super) fn short_title(line: &str) -> Option<String> {
    let line = line.trim();
    if line.is_empty() || line.ends_with(':') || line.ends_with('\u{ff1a}') {
        return None;
    }
    let chars: Vec<(usize, char)> = line.char_indices().collect();
    let mut end = line.len();
    for (n, (at, ch)) in chars.iter().enumerate() {
        let before = n.checked_sub(1).map(|before| chars[before].1);
        let next = chars.get(n + 1).map(|(_, next)| *next);
        let ends = match ch {
            ',' | ';' | '.' | '!' | '?' | '\u{2014}' | '\u{2013}' => next.is_none_or(char::is_whitespace),
            '-' => before == Some(' ') && next == Some(' '),
            '\n' => true,
            _ => false,
        };
        if ends && *at > 0 {
            end = *at;
            break;
        }
    }
    let clause = line[..end].trim();
    if clause.is_empty() {
        return None;
    }
    if clause.chars().count() <= TITLE_LETTERS {
        return Some(clause.to_string());
    }
    // One letter is the ellipsis; the cut falls between words, unless the first word alone is longer than the room.
    let head = crate::graphemes::head(clause, TITLE_LETTERS - 1);
    let whole_word = clause[head.len()..].starts_with(char::is_whitespace);
    let cut = if whole_word { head } else { head.rfind(char::is_whitespace).map_or(head, |at| &head[..at]) };
    Some(format!("{}\u{2026}", cut.trim_end()))
}

/// The words of the quiet line: where the pane is, its branch, and what the agent said last. What became of a pane is all it says:
/// where the pane was and what it said are over.
pub(super) fn quiet_words(ended: Option<String>, folder: Option<String>, branch: Option<String>, sentence: Option<String>) -> QuietWords {
    match ended {
        Some(ended) => QuietWords { place: Some(ended), branch: None, sentence: None },
        None => QuietWords { place: folder, branch, sentence },
    }
}

/// The colours of the primary button of a chip ("Set up", "Track"), in the pill's own words.
fn primary_colours(theme: &Theme) -> widgets::Colours {
    let primary = design::primary(theme);
    widgets::Colours { fill: primary.fill, text: primary.ink, hover: primary.hover, press: primary.pressed }
}

/// What a piece of the head gives up when the head is too narrow, the first of them first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    /// What the agent said last: it needs room of its own to be worth reading.
    Sentence,
    Branch,
    Silence,
    Suggestion,
    /// The word of a manager's badge, down to its crown, and then not even that (the pane's menu says it is one).
    Manager,
    Zoomed,
    /// All the buttons but the `...` and the close button: zoom and the splits are in the menu of the `...` then.
    Buttons,
    /// Where the pane is. The last of the quiet line to go, and what a pane that ended says in its place.
    Folder,
    /// The chip of a Thread whose agent was let go of: a state of the Thread, so it outlasts where the pane is.
    Asleep,
    /// The word that says how many programs run in the pane: it outlasts the folder, which the top bar and the Sessions panel say as well.
    Running,
    /// The words that say a pane needs a person, or failed: the tile says it by its colour and its tooltip when they go.
    State,
    /// The switch itself, behind the pane's menu: the last of all. The tile and the name are never given up.
    Form,
    /// The buttons that plugins put in the head, all together: the first of all to give way after the sign of Find (their lines are in the
    /// pane's menu), so that a plugin never takes room from anything the head had before it.
    Plugins,
    /// The sign that opens the Find of a Thread: the first of all, so that it takes room from nothing the head had without it and a head
    /// that lost it is the head that never had it. It also asks for the room of a name's caret (`NAME_CARET`) before it stays. Its line is in
    /// the pane's menu, and the key is Command-F.
    Find,
    /// The chip that says whose helper the pane is (`design38_helpers_fold`): the first to give way of all, with the button `To tab`, so that a head that lost
    /// it is the head that never had it, and nothing the head showed before it is given up for it. The pane's menu has a line that goes to the Manager.
    Parent,
    /// The button that takes a helper out of its Manager's tab: the same place in the order as the chip (a pane never has both), and the pane's menu has
    /// `Break pane out to a tab` for it.
    ToTab,
    /// The chip that a plugin put next to the title (`plugin_places.rs`): the very first of all to give way, so that a head that lost it is the head that never had it
    /// and nothing the head showed before it is given up for a plugin's word. The pane's menu has a line for its command.
    Place,
    /// The chip of a Terminal Manager's helpers (`roster_card.rs`): before every other piece, the plugin's chip included, for the same reason: a head that lost it is the head that
    /// never had it, and nothing the head showed without it is given up for it. The pane's menu has the line that opens the list.
    Roster,
    /// The speaker of a scene that has a sound (`scene_sound_head.rs`): before the sign of Find, so that a head that lost it is the head that never had it and nothing the head showed without it
    /// is given up for it. The pane's menu has the line that does what it does.
    Sound,
}

/// In the order they give way as the head narrows: the buttons of plugins, what the agent said, the branch, what the head offers (a
/// program that says nothing of itself, a program that may be an agent, a pane that was zoomed), the buttons behind the `...`, the
/// folder, the word that says how many programs run, the manager's badge (its word, then its crown), the words of a pane that needs a
/// person, the switch.
/// The word of what runs is a piece that the head did not have before, and it is wide (72 points): it goes before the crown, so that it
/// takes nothing from what the head showed without it (a head of 252 points showed the crown alone, and with the word after the crown
/// it lost both, the crown first and then the word that was too wide to stay: the crown would have fitted).
/// The chip that a plugin puts next to the title is before every other piece, the buttons of plugins and the sign of Find included: it is the plugin's word and not
/// the head's own, and a head that lost it is the head that never had it.
/// The folder is behind the buttons, not before them: at 360 points the head keeps the folder, the switch, the `...` and the close
/// button, and the buttons hold 108 points at rest that no one sees (102 while the buttons stood 2 apart: `build133` t4). The close button is
/// never given up (the buttons that go are the others), so the folder and the switch, which come after the buttons, give way 28 points sooner
/// than they would if the head kept the
/// `...` alone. The crown outlasts the folder: where the head is too narrow for both, the person is told that the pane is a manager and
/// not where it is (the top bar and the Sessions panel say where); the words of a pane that needs a person and the switch outlast the
/// crown. The switch is one icon of 24 points, so it is the last thing the head folds into the `...`, below any width at which a person
/// reads the rest. A plugin's buttons are first, so that what comes after them goes in the order it always did, and as if they were
/// not there. The sign of Find is before them (design19_find_strip): it came last into the head, from a strip over the Thread that took a
/// row of its own, and it is one icon of 24 points that the pane's menu and Command-F say as well, so what the head had before it is
/// never given up for it. The chip of a helper's Manager and the button `To tab` (`design38_helpers_fold`) are before all of them, for the same reason, and the chip of a Terminal
/// Manager's helpers (`roster_card.rs`) is before those.
const GIVEN_UP: [Piece; 19] = [
    Piece::Roster,
    Piece::Place,
    Piece::Parent,
    Piece::ToTab,
    Piece::Sound,
    Piece::Find,
    Piece::Plugins,
    Piece::Sentence,
    Piece::Branch,
    Piece::Silence,
    Piece::Suggestion,
    Piece::Zoomed,
    Piece::Buttons,
    Piece::Folder,
    Piece::Asleep,
    Piece::Running,
    Piece::Manager,
    Piece::State,
    Piece::Form,
];

impl Piece {
    /// Takes one step from the head: false when there is nothing left of this piece to give.
    fn give_up(self, fit: &mut HeaderFit) -> bool {
        fn drop_whole(slot: &mut ChipFit) -> bool {
            std::mem::replace(slot, ChipFit::Hidden) != ChipFit::Hidden
        }
        fn step(slot: &mut ChipFit) -> bool {
            slot.step_down().map(|next| *slot = next).is_some()
        }
        match self {
            Piece::Sentence => drop_whole(&mut fit.sentence),
            Piece::Branch => drop_whole(&mut fit.branch),
            Piece::Folder => drop_whole(&mut fit.folder),
            Piece::Silence => step(&mut fit.silence),
            Piece::Suggestion => step(&mut fit.suggestion),
            // The word, then the crown alone, then nothing: there is no half of the word.
            Piece::Manager => match fit.manager {
                ChipFit::Full | ChipFit::Ellipsis => {
                    fit.manager = ChipFit::Icon;
                    true
                }
                ChipFit::Icon => {
                    fit.manager = ChipFit::Hidden;
                    true
                }
                ChipFit::Hidden => false,
            },
            Piece::Zoomed => step(&mut fit.zoomed),
            // A chip of words has no shorter form: it is there, or the tile says it by its colour and its tooltip.
            Piece::State => drop_whole(&mut fit.state),
            Piece::Running => drop_whole(&mut fit.running),
            Piece::Asleep => drop_whole(&mut fit.asleep),
            Piece::Buttons => std::mem::replace(&mut fit.buttons, Buttons::Folded) != Buttons::Folded,
            Piece::Form => drop_whole(&mut fit.form),
            Piece::Plugins => drop_whole(&mut fit.plugins),
            Piece::Find => drop_whole(&mut fit.find),
            Piece::Parent => drop_whole(&mut fit.parent),
            Piece::ToTab => drop_whole(&mut fit.to_tab),
            Piece::Place => drop_whole(&mut fit.place),
            Piece::Roster => drop_whole(&mut fit.roster),
            Piece::Sound => drop_whole(&mut fit.sound),
        }
    }
}

/// How the pieces of a pane's head give way as the pane narrows, in the order of `GIVEN_UP`. The tile and the name never give way:
/// the name is cut with an ellipsis at `heading_max`, so that nothing overlaps and the buttons are never pushed out.
#[cfg(test)]
pub(super) fn header_fit(width: f32, chips: HeaderChips) -> HeaderFit {
    header_fit_with(width, chips, 0)
}

/// The same for a head that has `plugin_buttons` buttons that plugins put in it, drawn before the head's own. They are the first piece
/// to give way, so a head that has lost them is the head that has none, at that width.
pub(super) fn header_fit_with(width: f32, chips: HeaderChips, plugin_buttons: usize) -> HeaderFit {
    let present = |on: bool| if on { ChipFit::Full } else { ChipFit::Hidden };
    let mut fit = HeaderFit {
        zoomed: present(chips.zoomed),
        form: present(chips.form && !chips.hidden.switch),
        state: present(chips.state_chars.is_some()),
        running: present(chips.running),
        silence: present(chips.silence.is_some()),
        suggestion: present(chips.suggestion),
        sentence: present(chips.sentence_chars > 0),
        branch: present(chips.branch_chars > 0),
        folder: present(chips.folder_chars > 0),
        buttons: Buttons::Full,
        manager: present(chips.manager),
        heading_max: 340.0,
        name: ChipFit::Full,
        plugins: present(plugin_buttons > 0),
        find: present(chips.find && !chips.hidden.find),
        asleep: present(chips.asleep),
        parent: present(chips.parent_chars > 0),
        to_tab: present(chips.to_tab),
        place: present(chips.place_chars.is_some()),
        roster: present(chips.roster_chars.is_some()),
        sound: present(chips.sound),
    };
    // What the name asks for: its words, and after them the caret of a door (`NAME_CARET`), which the words do not count: a head that was full by the count
    // of the words alone cut the name's last letters where the caret stands (`golden_empty_turn_410` had `Claude C…` for `Claude Code`), and the pieces that
    // could have given way did not.
    let heading_w = (chips.heading_chars as f32 * NAME_LETTER + 5.0).clamp(30.0, 96.0) + if chips.door { NAME_CARET } else { 0.0 };
    // What stands round the pieces: the padding, the tile, and the gap that is before every piece but the first. The line that
    // holds the folder, the branch and the sentence is always a piece (it is what is left over), like the name and the buttons.
    let others = |fit: &HeaderFit| -> f32 {
        let chips_here = [fit.state, fit.running, fit.silence, fit.suggestion, fit.zoomed, fit.form, fit.manager, fit.find, fit.asleep, fit.parent, fit.to_tab, fit.place, fit.roster, fit.sound]
            .iter()
            .filter(|chip| **chip != ChipFit::Hidden)
            .count();
        // The padding and the gap are the style's (`design::pane_head`): one arithmetic, with the numbers of the head that is drawn.
        let head = crate::design::pane_head();
        head.pad() + TILE + (3 + chips_here) as f32 * head.gap
    };
    // 24 points for each button and the table's gap between them (`design::rhythm::BETWEEN_BUTTONS`, 4 since build133 t4; it was 2): the `...` and the
    // close button, or all six (four when the pane is alone in its tab: no zoom and no picture in picture), less the ones that the person hid.
    let buttons_w = |fit: &HeaderFit| {
        let count = match fit.buttons {
            Buttons::Folded => 2,
            Buttons::Full => {
                let hidden = chips.hidden;
                let own = usize::from(!hidden.split_right) + usize::from(!hidden.split_down);
                let company = if chips.zoomable { usize::from(!hidden.zoom) + usize::from(!hidden.float) } else { 0 };
                // The tools that a person turned on, where the pane can use them.
                let tools = usize::from(chips.rename && hidden.rename_tool) + usize::from(chips.reset && hidden.reset_tool);
                2 + own + company + tools
            }
        };
        count as f32 * controls::ICON_BUTTON + (count - 1) as f32 * crate::design::rhythm::BETWEEN_BUTTONS
    };
    let line_w = |fit: &HeaderFit| -> f32 {
        let letters = |on: ChipFit, count: usize, extra: usize| if on == ChipFit::Hidden { 0.0 } else { (count + extra) as f32 * LETTER };
        // The folder is cut by the line when it is long; the branch has its dot of separation ahead of it.
        letters(fit.folder, chips.folder_chars.min(FOLDER_LETTERS), 0)
            + letters(fit.branch, chips.branch_chars.min(BRANCH_LETTERS), 3)
            + if fit.sentence == ChipFit::Hidden { 0.0 } else { SENTENCE_ROOM }
    };
    let chips_width = |fit: &HeaderFit| -> f32 {
        let words_w = chips.state_chars.unwrap_or(0) as f32 * 6.2;
        let state_w = match fit.state {
            ChipFit::Full | ChipFit::Ellipsis => 16.0 + words_w.min(124.0),
            ChipFit::Icon | ChipFit::Hidden => 0.0,
        };
        let running_w = if fit.running == ChipFit::Hidden { 0.0 } else { RUNNING_WORD };
        let silence_w = match fit.silence {
            ChipFit::Full => if chips.silence == Some(true) { 236.0 } else { 164.0 },
            ChipFit::Ellipsis => if chips.silence == Some(true) { 114.0 } else { 76.0 },
            ChipFit::Icon => 32.0,
            ChipFit::Hidden => 0.0,
        };
        let suggestion_w = match fit.suggestion {
            ChipFit::Full => 196.0,
            ChipFit::Ellipsis => 120.0,
            ChipFit::Icon => 32.0,
            ChipFit::Hidden => 0.0,
        };
        let zoomed_w = match fit.zoomed {
            ChipFit::Full => 64.0,
            ChipFit::Ellipsis => 52.0,
            ChipFit::Icon => 30.0,
            ChipFit::Hidden => 0.0,
        };
        let form_w = if fit.form == ChipFit::Hidden { 0.0 } else { head_row::FORM_WIDTH };
        let manager_w = match fit.manager {
            ChipFit::Full | ChipFit::Ellipsis => MANAGER_FULL,
            ChipFit::Icon => MANAGER_ICON,
            ChipFit::Hidden => 0.0,
        };
        let find_w = if fit.find == ChipFit::Hidden { 0.0 } else { FIND_BUTTON };
        let sound_w = if fit.sound == ChipFit::Hidden { 0.0 } else { SOUND_BUTTON };
        let asleep_w = if fit.asleep == ChipFit::Hidden { 0.0 } else { ASLEEP_TARGET };
        let parent_w = if fit.parent == ChipFit::Hidden { 0.0 } else { PARENT_BASE + chips.parent_chars.min(PARENT_LETTERS) as f32 * LETTER };
        let to_tab_w = if fit.to_tab == ChipFit::Hidden { 0.0 } else { TO_TAB_WIDTH };
        let place_w = if fit.place == ChipFit::Hidden { 0.0 } else { PLACE_BASE + chips.place_chars.unwrap_or(0).min(PLACE_LETTERS) as f32 * LETTER };
        let roster_w = if fit.roster == ChipFit::Hidden { 0.0 } else { ROSTER_BASE + chips.roster_chars.unwrap_or(0).min(ROSTER_LETTERS) as f32 * LETTER };
        state_w + running_w + silence_w + suggestion_w + zoomed_w + form_w + manager_w + find_w + asleep_w + parent_w + to_tab_w + place_w + roster_w + sound_w
    };
    // Each plugin button is an icon button of the head's own size, with the gap that the buttons have between them.
    let plugins_w = |fit: &HeaderFit| if fit.plugins == ChipFit::Hidden { 0.0 } else { plugin_buttons as f32 * PLUGIN_BUTTON };
    let used = |fit: &HeaderFit| others(fit) + heading_w + buttons_w(fit) + plugins_w(fit) + chips_width(fit) + line_w(fit);
    // The sign comes only where the name keeps the caret of a door after its words (`NAME_CARET`), which the width of the words above does
    // not count where the head does not know that its name is a door: it is the first piece to give way, so it must never cut a name that the head
    // showed whole without it. A head that knows (`chips.door`) has the caret in the name's room already.
    let sign_needs = |fit: &HeaderFit| if fit.find == ChipFit::Hidden || chips.door { 0.0 } else { NAME_CARET };
    while used(&fit) + sign_needs(&fit) > width {
        if !GIVEN_UP.iter().any(|piece| piece.give_up(&mut fit)) {
            break;
        }
    }
    let room = width - (used(&fit) - heading_w);
    // The quiet line (the folder and the branch) is clear at rest and flexes, so a name that stopped at the edge of its room may take a little of the line's before it is
    // cut: the words of a name are a few points off the average that a letter is counted at (`NAME_LETTER`), and a head that stopped giving pieces up at that edge drew
    // `Cod…` for `Codex` with most of the head clear. It takes no more than it lacks of the room it was counted and no more than the line has, so nothing else moves.
    let borrowed = (heading_w + NAME_BORROW - room).clamp(0.0, line_w(&fit));
    fit.heading_max = (room + borrowed).clamp(36.0, 340.0);
    // The name is the one thing that never gave way for the others, and it is not drawn where its room holds under three of its letters (or all of them,
    // where it has fewer): what is left of it is one letter and an ellipsis, and the tile says what the pane is by its face. The room is what the draw
    // keeps for the words: the caret of a door, or the little that the next piece is given (`NAME_SLACK`).
    let least = chips.heading_chars.min(NAME_LETTERS_LEAST) as f32 * NAME_LETTER;
    if room - if chips.door { NAME_CARET } else { NAME_SLACK } < least {
        fit.name = ChipFit::Hidden;
    }
    fit
}

// What the pieces of the head take, in points. The quiet line is cut by the flex of the row, so a guess that is a little long only
// has a piece give way a little early, and one that is a little short cuts the sentence a little more.
/// The padding and the gap of the comfortable head, which the tests of the widths are written for (the numbers are the table `design::PANE_HEAD_COMFORTABLE`;
/// the head that is drawn asks `design::pane_head`).
#[cfg(test)]
const PAD: f32 = crate::design::PANE_HEAD_COMFORTABLE.left + crate::design::PANE_HEAD_COMFORTABLE.right;
#[cfg(test)]
const GAP: f32 = crate::design::PANE_HEAD_COMFORTABLE.gap;
/// The tile in front of the name.
const TILE: f32 = 20.0;
/// What a button that a plugin puts in the head takes: the button (24) and the gap before it (the table's, `design::rhythm::BETWEEN_BUTTONS`).
const PLUGIN_BUTTON: f32 = controls::ICON_BUTTON + crate::design::rhythm::BETWEEN_BUTTONS;

/// What a head cannot do without, whatever its width: the padding, the tile, the gaps before the name, the line and the buttons, and the two buttons that stay, the `...` and the
/// close button (`header_fit_with` folds the others and cuts the name to leave them room). A card whose head has less than this has the close button standing outside it.
pub(super) fn head_least() -> f32 {
    let head = crate::design::pane_head();
    head.pad() + TILE + 3.0 * head.gap + 2.0 * controls::ICON_BUTTON + crate::design::rhythm::BETWEEN_BUTTONS
}
/// One letter of the quiet line (12.5 points).
const LETTER: f32 = 5.8;
/// The most letters of a folder that are counted: a longer one is cut by the line.
const FOLDER_LETTERS: usize = 24;
const BRANCH_LETTERS: usize = 16;
/// What a sentence of the agent needs to be worth reading, with the gap before it.
const SENTENCE_ROOM: f32 = 168.0;
/// The switch between the thread and the screen: one icon button of the head's own size (the gap before it is counted with the others').
const FORM_BUTTON: f32 = controls::ICON_BUTTON;
/// The sign that opens the Find of a Thread: one icon button of the head's own size (the gap before it is counted with the others').
const FIND_BUTTON: f32 = controls::ICON_BUTTON;
/// The speaker of a scene that has a sound: one icon button of the head's own size (the gap before it is counted with the others').
const SOUND_BUTTON: f32 = controls::ICON_BUTTON;
/// What the sign of Find says when it is rested on, and the line of the pane's menu that takes its place where the head has no room.
const FIND_WORDS: &str = tr_const!("Find in this Thread");
/// What the caret of a name that is a door takes after its words: 2 points of gap and the glyph. A head that has a door (`HeaderChips::door`) counts
/// it in the name's room; a head that has none still has the sign of Find ask for this much more before it stays: two Claude Code Threads side by
/// side in a window of 860 points showed their names whole, and a sign that took the last 16 points of a name's room cut the last letter
/// (`menus_dead_ends_tests`).
pub(super) const NAME_CARET: f32 = 16.0;
/// What the draw keeps back from the room of a name that is a plain label, so that its words never touch the piece after it.
const NAME_SLACK: f32 = 7.0;
/// What a name may take of the quiet line's room beyond the room it was counted (`header_fit_with`): the line is clear at rest and flexes, the words of a name are a few
/// points off the average that a letter is counted at, and a name is not to be cut for a line that nobody sees while the line has the room to give.
pub(super) const NAME_BORROW: f32 = 12.0;
/// What a letter of a name takes (13 points, medium weight), as the fit counts it: the room that the name is given is its letters times this, and a
/// name is drawn only where its room holds `NAME_LETTERS_LEAST` of them.
pub(super) const NAME_LETTER: f32 = 7.4;
/// The fewest letters of a name that are worth drawing: a name that is cut to fewer is one letter and an ellipsis (`C…`), which says nothing.
pub(super) const NAME_LETTERS_LEAST: usize = 3;
/// The word that says how many processes run in the pane (`12 processes`: a pill of 20, 8 of room each side of the words; it was 72 for `12 running`).
const RUNNING_WORD: f32 = 84.0;
/// Keep the wake target larger than the visible status dot.
const ASLEEP_TARGET: f32 = 20.0;
const ASLEEP_TIP_MORE: &str = tr_const!("Your next message wakes it.");
/// What a chip that a plugin put next to the title takes besides its letters: the padding of the pill (7 each side), a picture or an icon (14) and the gap after it (4).
const PLACE_BASE: f32 = 32.0;
/// The badge of a manager: the crown and its word, and the crown alone.
const MANAGER_FULL: f32 = 78.0;
const MANAGER_ICON: f32 = 26.0;

impl Workspace {
    /// Whether a menu or a card of this pane hangs from its head now: the pointer is on that and not on the head, so the head stays as it is meanwhile and what comes with the pointer
    /// on the head (its buttons, and the bar's that lie over it) is held drawn. It is also held whole while the setting `pane_head` is `always` and while a hand brought it back
    /// (`head_is_shown_whole`). The key that shows the heads for a few seconds holds every pane's head the same way (`glance.rs`).
    pub(super) fn head_held_open(&self, id: PaneId) -> bool {
        self.heads_glance_holds() || self.head_is_shown_whole(id) || self.head_has_menu(id)
    }

    /// Whether a menu or a card of this pane hangs from its head now (its hand-off door, its `...`, the card of its programs or of its services).
    pub(super) fn head_has_menu(&self, id: PaneId) -> bool {
        self.pane_menu.as_ref().is_some_and(|menu| menu.pane == id) || panes::pane_hud_popover().is_some_and(|open| *open.key() == self.hud_key(id))
    }

    /// Whether a menu or a card hangs from the head of a card at the window's top, the heads that lie in the row of the window's own buttons (`top_room_of`): the pointer is on that and below the row,
    /// and the row that those heads are drawn with stays up while it is open (`chrome_pill.rs`, `strip_hide.rs`), so a head and its menu are not two things that come and go by themselves.
    pub(super) fn heads_menu_holds(&self) -> bool {
        self.layout.panes.iter().any(|(pane, rect)| rect.y <= design::GLASS_GUTTER + 0.5 && self.head_has_menu(*pane))
    }

    /// The window button and the pane ellipsis have different actions. A bot adds the same leading
    /// group to either menu, with the full bot menu still available for organizing it and visiting work.
    fn open_header_actions(&mut self, id: PaneId, at: gpui_kit::Point<gpui_kit::Pixels>, window_menu: bool, window: &mut Window, cx: &mut Context<Self>) {
        use super::menus::{LineDo, PaneMenuKind, PaneMenuLines};
        use crate::chat_ui::SpaceAct;
        let tie = self.panes.get(&id).filter(|pane| pane.shows_chat() && !pane.page).and_then(|_| self.space_tie(id, cx));
        let Some(tie) = tie else {
            if window_menu {
                self.open_window_menu(id, at, window, cx);
            } else {
                self.open_head_menu(id, at, window, cx);
            }
            return;
        };
        self.note_focus(id, cx);
        let lines = if window_menu {
            PaneMenuLines { groups: self.window_groups_of(id, cx) }
        } else {
            // pane_facts supplies header_menu_rows. Retain the selection before the menu takes focus.
            let mut lines = super::menus::pane_menu_lines(PaneMenuKind::Head, self.pane_facts(id, PaneMenuKind::Head, cx));
            if let Some(words) = self.selected_in(id, cx) {
                for line in lines.groups.iter_mut().flatten() {
                    if let LineDo::Pane(act @ (PaneDo::Copy | PaneDo::Ask | PaneDo::AskWhich)) = line.what {
                        line.what = LineDo::Words(act, words.clone());
                    }
                }
            }
            lines
        };
        enum BotAction {
            Thread,
            Duplicate,
            PutAway(u64),
            Space(SpaceAct),
        }
        let Some(revision) = self.assistants_seen().snapshot.get(&tie.assistant).map(|bot| bot.revision) else { return };
        let actions = [
            (0, tr!("Open Thread"), assets::CHAT, "assistant-menu-new-thread", BotAction::Thread),
            (0, tr!("Edit…"), assets::PENCIL, "assistant-menu-edit", BotAction::Space(SpaceAct::Edit)),
            (0, tr!("Memory"), assets::BOOK, "assistant-menu-decisions", BotAction::Space(SpaceAct::Open(crate::assistant_space::Go::Decisions))),
            (1, tr!("Duplicate…"), assets::COPY, "assistant-menu-like", BotAction::Duplicate),
            (1, tr!("Share template…"), assets::LINK, "assistant-menu-share", BotAction::Space(SpaceAct::ShareRole)),
            (1, tr!("More options"), assets::BOT, "chat-addressee-more", BotAction::Space(SpaceAct::Menu(at))),
            (2, tr!("Put away"), assets::ARCHIVE, "assistant-menu-put-away", BotAction::PutAway(revision)),
        ];
        let says = format!("{}, {}", actions.iter().map(|row| row.1).collect::<Vec<_>>().join(", "), lines.says());
        let theme = self.theme;
        let owner = cx.entity().downgrade();
        let popup = controls::build_menu(window, cx, None, move |menu, _, _| {
            let items = actions.into_iter().map(|(group, label, icon, key, act)| {
                let (owner, tie) = (owner.clone(), tie.clone());
                let item = controls::menu_item(move |_, _| {
                    let look = controls::MenuLook { icon: Some(icon), ..Default::default() };
                    probe::named(controls::menu_line(label, look, true, theme), || key.to_string())
                }).on_click(move |_, window, cx| {
                    owner.update(cx, |this, cx| {
                        this.close_pane_menu(window, cx);
                        if this.space_tie(id, cx).as_ref() != Some(&tie) {
                            this.say_here(tr!("Assistant unavailable. Try again.").to_string(), true, cx);
                            return;
                        }
                        match &act {
                            BotAction::Thread => {
                                this.space_conversation(id, &tie.assistant, cx);
                                this.focus_pane(id, window, cx);
                            }
                            BotAction::Duplicate => this.open_assistant_sheet_like(tie.assistant.clone(), window, cx),
                            BotAction::PutAway(revision) => this.archive_assistant(&tie.assistant, *revision, cx),
                            BotAction::Space(act) => this.assistant_space_acted(id, act.clone(), window, cx),
                        }
                    }).ok();
                });
                (group, item)
            }).collect();
            let mut menu = controls::grouped(menu.min_w(px(268.0)), items);
            for group in lines.groups {
                menu = menu.separator();
                for line in group {
                    let owner = owner.clone();
                    let enabled = line.enabled;
                    let what = line.what;
                    let opens = matches!(what, LineDo::Tabs);
                    let item = controls::menu_item(move |_, _| {
                        let look = controls::MenuLook {
                            icon: line.icon.or(Some(assets::BLANK)),
                            keys: (!line.shortcut.is_empty()).then(|| line.shortcut.into()),
                            note: (!line.note.is_empty()).then(|| line.note.into()),
                            destructive: line.destructive,
                        };
                        let row = controls::menu_line(line.label.clone(), look, enabled, theme)
                            .id(SharedString::from(line.key.clone()))
                            .when(opens, |row| row.child(glyph(assets::CHEVRON_RIGHT, controls::ICON_SMALL, theme.text_dim)))
                            .when(line.checked, |row| row.child(glyph(assets::CHECK, controls::ICON_SMALL, theme.text)))
                            .when_some(line.why_not, |row, why| {
                                if line.why_title.is_empty() { row.tooltip(widgets::tip_of(why.to_string(), None, theme)) }
                                else { row.tooltip(widgets::tip_with(line.why_title.to_string(), why.to_string(), theme)) }
                            });
                        probe::named(row, || format!("pane-menu-{}", line.key))
                    }).disabled(!enabled).on_click(move |_, window, cx| {
                        owner.update(cx, |this, cx| this.line_do(what.clone(), id, at, window, cx)).ok();
                    });
                    menu = menu.item(item);
                }
            }
            menu
        });
        self.remember_menu_return_focus(window, cx);
        let let_go = cx.subscribe_in(&popup, window, |this, _, _: &DismissEvent, window, cx| this.close_pane_menu(window, cx));
        let focus = popup.focus_handle(cx);
        Self::focus_popup_menu_first_item(&focus, window, cx);
        self.pane_menu_focus = Some(focus);
        self.pane_menu = Some(PaneMenu { pane: id, at: (f32::from(at.x), f32::from(at.y)), says, door: None, popup, _let_go: let_go });
        self.files_menu = None;
        self.mark_menu = None;
        cx.notify();
    }

    /// The lines the pane's menu gets: what the header does not carry (the services of the project, what runs in the pane), and the
    /// chips of the header that had no room in a narrow pane.
    pub(super) fn header_menu_rows(&self, id: PaneId, cx: &gpui_kit::App) -> Vec<(String, String, HeaderMenuDo, bool)> {
        let Some(pane) = self.panes.get(&id) else {
            return Vec::new();
        };
        let Some(width) = self.layout.rect_of(id).map(|rect| rect.w) else {
            return Vec::new();
        };
        let shows_chat = pane.shows_chat();
        let bot = shows_chat.then(|| self.addressee_of(id, cx)).flatten();
        let switch_to = self.form_to_switch_to(id, cx);
        // The same as the head says (`render_pane`): a pane that is switched has its control until the other form has drawn.
        let has_form_switch = forms::shows_form_switch(switch_to) || pane.held().is_some() || self.flight_of(id, cx).is_some();
        let (heading, dir, exited, lost, reconnecting, status, process, asking) = {
            let terminal = pane.terminal.read(cx);
            (
                self.heading_of(terminal),
                crate::given_folders::head_place(terminal.short_dir(), &terminal.also_in()),
                terminal.exited,
                terminal.lost,
                // The head says that the link is picked up again by the same rule as the pill over the field (`Terminal::link_says`): not for a link that is back at once.
                terminal.link_says() == Some(crate::terminal::LinkWord::Mending),
                terminal.status.clone(),
                terminal.process.clone(),
                // The head leaves what a card asks to the card (see `render_pane`), and what the card of a Thread that did not open says.
                shows_chat && terminal.chat().is_some_and(|log| log.asked().is_some() || crate::chat_states::did_not_open(log)),
            )
        };
        // The name that a person gave the pane is what the head says, and the width arithmetic counts its letters (`pane_names.rs`).
        let heading = self.given_name(id).map_or(heading, str::to_string);
        let silence = self
            .silence_of(process.as_deref(), status.is_some(), pane.seen.is_some())
            .filter(|_| exited.is_none() && !lost);
        let said = match &status {
            Some(status) if status.state == AgentState::Working && pane.seen == Some(Seen::Asking) => Some("waiting"),
            Some(status) => Some(match status.state {
                AgentState::Working => "working",
                AgentState::Waiting => "waiting",
                AgentState::Done => "done",
                AgentState::Error => "failed",
            }),
            None => match pane.seen {
                Some(Seen::Working) => Some("working"),
                Some(Seen::Asking) => Some("waiting"),
                None => None,
            },
        }
        .filter(|_| exited.is_none() && !lost && !asking);
        let ended = if shows_chat { pane.terminal.read(cx).chat().and_then(ended_badly) } else { None };
        let line_in_sight = pane.chat.as_ref().is_none_or(|chat| chat.read(cx).end_in_sight(cx));
        let (said, keeps_line) = ended_says(said, ended, line_in_sight);
        let said = limit_word(said, status.as_ref().and_then(|status| status.message.as_deref()));
        let chip = self.pane_says(id, said.map(state_of_word), cx, |view| view.chip());
        let stood = pane.terminal.read(cx).status_age().map_or(0, |age| age.as_secs());
        let found = self.limit_found_of(pane.terminal.read(cx), crate::limits::now());
        let chip = limit_chip(said, status.as_ref().and_then(|status| status.message.as_deref()), chip, stood, found);
        let branch = pane.project.as_ref().and_then(|project| project.branch.clone()).filter(|_| exited.is_none() && !lost);
        let sentence = status
            .as_ref()
            .and_then(|status| status.message.as_deref())
            .and_then(head_sentence)
            .filter(|_| !asking && keeps_line);
        let wait = link_wait(&self.link_as_shown(cx));
        let says_where = self.head_says_where(shows_chat);
        let quiet = quiet_words(
            ended_words(exited, lost, reconnecting, wait.as_ref().map(|(words, _)| words.as_str()), self.machine.as_deref()).or_else(|| self.replay_words(id, cx)),
            place_beside(&heading, dir.filter(|_| says_where && bot.is_none())),
            branch.filter(|_| says_where),
            sentence,
        );
        let helpers = if exited.is_none() && !lost {
            status.as_ref().map_or(0, |status| status.subagents.iter().filter(|sub| !sub.done).count())
        } else {
            0
        };
        let suggestion = self.suggestion(id).filter(|_| exited.is_none() && !lost);
        let zoom = self.zoom_state(id);
        let dead = exited.is_some() || lost;
        // What runs in the pane, and what its project can start: the header has the first as a word (when it has room), the menu has both.
        let running = self.pane_running(id, f32::INFINITY, dead, cx);
        // A Thread has no word for them in its head, and the chip at its foot counts what its agent told that it left running: what the agent started
        // and did not tell of is a line here, for a window too narrow for any other way to the card (`b948`).
        let thread_running = self.thread_running(id, dead, cx);
        let services = self.pane_has_services(id, shows_chat, dead, cx);
        let state = link_chip(self.session.is_quiet(), dead).or_else(|| state_chip(said, &chip, dead));
        let letters = |words: &Option<String>| words.as_deref().map_or(0, |words| words.chars().count());
        // The buttons of plugins that the person hid are lines of the menu, as the ones that had no room are; the head counts only the rest.
        let pane_hidden = self.config.pane_buttons();
        let (plugin_buttons, plugins_off): (Vec<_>, Vec<_>) =
            self.pane_plugin_buttons(id, cx).into_iter().partition(|button| !pane_hidden.has(&button.pane_probe()));
        // What the head has of the pane that began this one: the chip that goes to it, or the button that takes this one out of its tab.
        let doors = self.head_doors(id, cx);
        // The chip that a plugin put next to the title, if one did: the same on every head.
        let place = self.place_chip();
        // The chip of a Terminal Manager's helpers, when the pane is one that has some.
        let roster = self.head_roster(id, cx).filter(|_| !dead);
        // The speaker of the scene that the Thread wears, where the scene has a sound.
        let speaker = self.head_speaker(id, cx);
        let fit = header_fit_with(
            width,
            HeaderChips {
                heading_chars: heading_letters(bot.as_ref(), &heading),
                zoomed: zoom == Some(true),
                form: has_form_switch,
                state_chars: state.as_ref().map(|chip| letters(&chip.text)),
                running: running.is_some(),
                silence: silence.map(|silence| matches!(silence, rail::Silence::SetUp(_))),
                suggestion: suggestion.is_some(),
                zoomable: zoom.is_some(),
                folder_chars: letters(&quiet.place),
                branch_chars: letters(&quiet.branch),
                sentence_chars: letters(&quiet.sentence),
                manager: self.session.is_manager(id),
                door: self.head_name_is_door(id, cx),
                find: self.head_has_find(id, cx),
                asleep: self.is_asleep(id, cx),
                parent_chars: match &doors {
                    Some(Doors::Parent { name, .. }) => name.chars().count(),
                    _ => 0,
                },
                to_tab: doors == Some(Doors::ToTab),
                place_chars: place.as_ref().map(PlaceView::letters),
                hidden: PaneHide::of(&pane_hidden),
                rename: self.can_rename_pane(id),
                reset: self.can_reset_terminal(id),
                roster_chars: roster.map(HelperCount::letters),
                sound: speaker.is_some(),
            },
            plugin_buttons.len(),
        );
        let mut rows = Vec::new();
        if services {
            rows.push((tr!("Services\u{2026}").to_string(), "services".to_string(), HeaderMenuDo::Services, true));
        }
        rows.extend(self.task_run_rows(id, cx));
        if let Some(count) = running.as_ref().map(|running| running.count).or(thread_running) {
            // The count is a bare number after the name: the line says what it is, and the head says it with its word.
            rows.push((format!("{} \u{b7} {}", tr!(crate::words_running::PROCESSES.name), count), "processes".to_string(), HeaderMenuDo::Processes, true));
        }
        // The chip of the helpers, which the head had no room for: the line that opens their list.
        if fit.roster == ChipFit::Hidden
            && let Some(count) = roster
        {
            rows.push((format!("{}\u{2026}", helpers_words(count.helpers)), "roster".to_string(), HeaderMenuDo::Roster, true));
        }
        if fit.form == ChipFit::Hidden && has_form_switch {
            // The words of the button, which the head had no room for: the same two in the menu.
            let shown_is_chat = pane.form_shown_is_chat();
            let button = forms::switch_button(shown_is_chat);
            let key = if shown_is_chat { "form-screen" } else { "form-chat" };
            // While the form opens and the one it came from cannot be opened again, the line says so, as the icon's tip does.
            let still_opening = self.flight_of(id, cx).is_some_and(|flight| flight.says_still_opening());
            let words = if still_opening { tr!(forms::STILL_OPENING_TIP) } else { button.tip };
            rows.push((words.to_string(), key.to_string(), HeaderMenuDo::SwitchForm(button.to), true));
        }
        // The sign of Find of a Thread, which the head had no room for: its words, and Command-F beside them (`menus::pane_facts`).
        if self.head_has_find(id, cx) && fit.find == ChipFit::Hidden {
            rows.push((tr!(FIND_WORDS).to_string(), "find-in-thread".to_string(), HeaderMenuDo::FindInThread, true));
        }
        // The sound of the scene that the Thread wears, where it has one: its volume, its ambience, and the line of the speaker where the head had no room for it.
        rows.extend(self.scene_sound_rows(id, fit.sound != ChipFit::Hidden, cx));
        // The chip of a Thread that sleeps, which the head had no room for: the line that wakes it.
        if self.is_asleep(id, cx) && fit.asleep == ChipFit::Hidden {
            rows.push((tr!("Wake this Thread").to_string(), "wake-thread".to_string(), HeaderMenuDo::Wake, true));
        }
        // A Thread whose agent is up: the line that lets it go to sleep now, at the person's word. One that sleeps has the line that wakes it.
        if self.can_be_put_to_sleep(id, cx) {
            rows.push((tr!("Sleep").to_string(), "sleep-thread".to_string(), HeaderMenuDo::Sleep, true));
        }
        // The chip that says whose helper the pane is, which the head had no room for: the line that goes to the Manager.
        if fit.parent == ChipFit::Hidden
            && let Some(Doors::Parent { manager, name }) = doors
        {
            rows.push((tr_f!("Go to {name}", name = name), "go-to-manager".to_string(), HeaderMenuDo::GoToManager(manager), true));
        }
        if fit.silence == ChipFit::Hidden
            && let Some(silence) = silence
        {
            match silence {
                rail::Silence::SetUp(which) => {
                    rows.push((tr_f!("Set up {}", which.title()), "set-up".to_string(), HeaderMenuDo::SetUp, true));
                }
                rail::Silence::Restart(_) => {
                    rows.push((tr!("Restart it to see its state").to_string(), "restart-state".to_string(), HeaderMenuDo::Info, false));
                }
            }
        }
        if fit.suggestion == ChipFit::Hidden
            && let Some(program) = suggestion
        {
            rows.push((tr!("Track as agent").to_string(), "track-agent".to_string(), HeaderMenuDo::Track(program.clone()), true));
            rows.push((tr!("Not an agent").to_string(), "not-agent".to_string(), HeaderMenuDo::NotAnAgent(program), true));
        }
        if fit.branch == ChipFit::Hidden
            && let Some(branch) = quiet.branch
        {
            rows.push((tr_f!("Branch: {branch}", branch = branch), "branch".to_string(), HeaderMenuDo::Info, false));
        }
        // The words of the chip had no room: the tile says it by its colour and its tooltip, and the menu in words.
        if fit.state == ChipFit::Hidden
            && state.is_some()
            && let Some(word) = said
        {
            rows.push((tr_f!("Status: {word}", word = word), "status".to_string(), HeaderMenuDo::Info, false));
        }
        // The subagents are in no chip: the line says how many are at work.
        if helpers > 0 {
            rows.push((
                tr_n!(helpers, "{n} subagent", "{n} subagents"),
                "subagents".to_string(),
                HeaderMenuDo::Info,
                false,
            ));
        }
        if let Some(session_id) = pane_session_id(shows_chat, pane.terminal.read(cx)) {
            rows.push((
                tr!("Copy session ID").to_string(),
                "copy-session-id".to_string(),
                HeaderMenuDo::CopySessionId(session_id),
                true,
            ));
        }
        // The Thread as a document, beside the number of its session: only where the pane shows a Thread that has had something said in it.
        if self.has_thread_document(id, cx) {
            rows.push((tr!("Copy Thread as Markdown").to_string(), "copy-thread-markdown".to_string(), HeaderMenuDo::CopyThreadMarkdown, true));
            rows.push((tr!("Export Thread\u{2026}").to_string(), "export-thread".to_string(), HeaderMenuDo::ExportThread, true));
            rows.push((tr!("Export Thread as Markdown\u{2026}").to_string(), "export-thread-markdown".to_string(), HeaderMenuDo::ExportThreadMarkdown, true));
        }
        // The work of the last turn that the reader has looked at can be marked as not seen: the `New` line comes back over it.
        if self.can_mark_thread_unread(id, cx) {
            rows.push((tr!("Mark as unread").to_string(), "mark-thread-unread".to_string(), HeaderMenuDo::MarkThreadUnread, true));
        }
        // A folder for the next Thread of this agent, where the agent takes more than the one it works in (`add_folder.rs`): a folder is told to an agent as a session begins, so the Thread
        // that is open is not given it, and the line says so in its own words.
        if self.folder_taker_of(id, cx).is_some() {
            rows.push((tr!("Add folder to next Thread\u{2026}").to_string(), "add-folder".to_string(), HeaderMenuDo::AddFolder, true));
        }
        // The pane's own number, which `cursio ps` prints and `cursio read` and `cursio send` take: every pane has one to copy.
        rows.push((tr!("Copy pane number").to_string(), "copy-pane-number".to_string(), HeaderMenuDo::CopyPaneNumber, true));
        // What the foot line, the agents and the commands told, kept in a list: the row says how many problems in it nobody has looked at (facts never count). Every head has it, the one
        // that carries the window's lines too: the dot that a `...` wears for a notice (`notices_unseen_at`) goes to a line of the menu that `...` opens, and the window's menu has the
        // same line (`one_row.rs`).
        rows.push((super::notices_list::menu_words(self.notices_unseen()), "notices".to_string(), HeaderMenuDo::Notices, true));
        // The door to the agent's in-window settings sheet, when the pane shows a Thread of an agent that has one (`vendors::settings_door`).
        if shows_chat
            && let Some(label) = pane.chat.as_ref().and_then(|chat| chat.read(cx).settings_door(cx))
        {
            rows.push((label.to_string(), settings_row_key(label).to_string(), HeaderMenuDo::OmpSettings, true));
        }
        // The same door in the agent's own screen, which has no field to type `/settings` into (`omp_door`).
        if let Some(label) = self.omp_screen_door(id, cx) {
            rows.push((label.to_string(), settings_row_key(label).to_string(), HeaderMenuDo::OmpSettings, true));
        }
        // The buttons that plugins put in the head and that had no room: a line for each, with the plugin's name beside it.
        // The ones that the person hid have their lines whatever the room is.
        if fit.plugins == ChipFit::Hidden {
            rows.extend(plugins::plugin_menu_rows(&plugin_buttons));
        }
        rows.extend(plugins::plugin_menu_rows(&plugins_off));
        // The chip that a plugin put next to the title, when the head had no room for it: the line that runs its command, if it has one.
        if fit.place == ChipFit::Hidden {
            rows.extend(place.as_ref().and_then(PlaceView::menu_row));
        }
        // What plugins put in the menu as items of their own (`pane.menu`): one line for each running plugin that put one, in the menu of every head.
        rows.extend(self.place_menu_rows());
        rows.extend(button_rows(fit.buttons));
        rows
    }

    /// Whether the head of the pane has the sign of Find: the pane shows a Thread that draws its list. While a session loads, or could not
    /// be had, or the pane is under 200 points and the Thread is given up, the list is not drawn and no bar would be (`ChatView::can_find`):
    /// the key is all there is then, as it was.
    fn head_has_find(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| pane.shows_chat() && pane.chat.as_ref().is_some_and(|chat| chat.read(cx).can_find(cx)))
    }

    /// Whether the bar of the find of the pane is open, the Thread's or the Terminal's.
    fn find_is_open_in(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| match (pane.shows_chat(), pane.chat.as_ref()) {
            (true, Some(chat)) => chat.read(cx).find_is_open(),
            _ => pane.view.read(cx).find.is_some(),
        })
    }

    /// The sign of the Find of the Thread in a pane, in the pane's head: the magnifier, of the head's own size, seen while the pointer is on
    /// the pane as the head's other signs are. A press is what Command-F is (`Command::Find`, so the sheet of an agent's settings and the
    /// Terminal behind a Thread are asked as the key asks them), with the keyboard in this pane. It has the name that the button had in the
    /// strip over the Thread, which scripts know it by.
    fn find_sign(&self, id: PaneId, group: SharedString, menu_open: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            controls::icon_button(("pane-find", id), assets::SEARCH, theme)
                .chrome()
                .shown_with(group)
                .when(!menu_open, |btn| btn.tip(tr!(FIND_WORDS), keys_or("find", "\u{2318}F")))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.focus_pane(id, window, cx);
                    this.run_command(Command::Find, window, cx);
                }))
                .on_mouse_down(MouseButton::Right, self.hide_on_right_press("chat-find-open", cx)),
            || "chat-find-open".to_string(),
        )
        .into_any_element()
    }

    /// Whether a plugin has a line in the menu of the head of pane `id` that runs `action` now: a button of it (the menu has the ones that the head had no room for), its chip next to the
    /// title, or its item (`pane.menu`). A menu stays open while the plugins come and go, so the line that was picked in it is looked for among these by its plugin and its command, never by
    /// its words: two plugins of one name may say the same words for the same command.
    fn head_has_plugin_line(&self, id: PaneId, plugin: &str, action: &str, cx: &gpui_kit::App) -> bool {
        let mut rows = plugins::plugin_menu_rows(&self.pane_plugin_buttons(id, cx));
        rows.extend(self.place_chip().as_ref().and_then(PlaceView::menu_row));
        rows.extend(self.place_menu_rows());
        rows.iter().any(|(_, _, what, _)| matches!(what, HeaderMenuDo::Plugin { plugin: from, action: runs } if from == plugin && runs == action))
    }

    pub(super) fn header_menu_do(&mut self, what: HeaderMenuDo, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.pane_menu = None;
        self.focus_current(window, cx);
        match what {
            HeaderMenuDo::SwitchForm(want) => self.switch_form_with(id, Some(want), false, window, cx),
            HeaderMenuDo::SetUp => self.set_up_pane(id, cx),
            HeaderMenuDo::Track(program) => self.teach(&program, id, cx),
            HeaderMenuDo::NotAnAgent(program) => self.not_an_agent(&program, cx),
            HeaderMenuDo::Info => {}
            HeaderMenuDo::GoToManager(manager) => self.go_to_manager(manager, window, cx),
            HeaderMenuDo::Services => self.toggle_pane_services_popover(id, cx),
            HeaderMenuDo::Processes => self.toggle_pane_proc_popover(id, cx),
            HeaderMenuDo::Roster => self.toggle_pane_roster_popover(id, cx),
            HeaderMenuDo::SplitRight => {
                self.focus_pane(id, window, cx);
                self.split(Axis::Columns, window, cx);
            }
            HeaderMenuDo::SplitDown => {
                self.focus_pane(id, window, cx);
                self.split(Axis::Rows, window, cx);
            }
            HeaderMenuDo::CopySessionId(session_id) => {
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(session_id));
                self.say(id, tr!("Session ID copied").to_string(), false, cx);
                cx.emit(WorkspaceEvent::Tell(tr!("Session ID copied").to_string()));
            }
            // The menu was made when it opened: a plugin that went since, or that no longer has the line, is asked nothing, nor is another that says the same words.
            HeaderMenuDo::Plugin { plugin, action } => {
                if self.head_has_plugin_line(id, &plugin, &action, cx) {
                    self.run_plugin_command_in(&plugin, &action, Some(id));
                }
            }
            HeaderMenuDo::OmpSettings => self.open_omp_settings_from_head(id, window, cx),
            // What Command-F does, with the keyboard in this pane: the Thread of the pane is asked (`open_find`), never a way of its own.
            HeaderMenuDo::SceneSound => self.press_scene_sound(cx),
            HeaderMenuDo::SceneVolume => self.press_scene_volume(cx),
            HeaderMenuDo::SceneAmbience => self.press_scene_ambience(cx),
            HeaderMenuDo::FindInThread => {
                self.focus_pane(id, window, cx);
                self.run_command(Command::Find, window, cx);
            }
            HeaderMenuDo::Wake => self.wake_thread(id, cx),
            HeaderMenuDo::Sleep => self.sleep_thread(id, window, cx),
            HeaderMenuDo::CopyPaneNumber => self.copy_pane_number(id, cx),
            HeaderMenuDo::Notices => self.toggle_notices(window, cx),
            HeaderMenuDo::CopyThreadMarkdown => self.copy_thread_markdown(id, cx),
            HeaderMenuDo::ExportThread => self.export_thread(id, window, cx),
            HeaderMenuDo::ExportThreadMarkdown => self.export_thread_markdown(id, window, cx),
            HeaderMenuDo::MarkThreadUnread => self.mark_thread_unread(id, cx),
            HeaderMenuDo::RunTask(action) => self.run_task_of_pane(id, action, window, cx),
            HeaderMenuDo::StopTaskRun => self.stop_task_of_pane(id, cx),
            HeaderMenuDo::AddFolder => self.add_folder(id, window, cx),
        }
        cx.notify();
    }

    /// The one chip of a pane's header, for what needs words: that the pane waits for the person, that it failed, that it was stopped.
    /// How the pane stands is the dot of its tile, and what the tile says besides is in its tooltip.
    ///
    /// The chip that says the computer does not answer is also the way to try again at once (`Retry now`, the same as the button in the
    /// computer's chip in the bar, which the strip of tabs may cover): a press cuts the link that does not answer and makes a new one.
    /// `head` is the head's band and whether the chip is drawn while the pointer is not on it (`AtRest`).
    fn state_chip_view(&self, id: PaneId, chip: &StateChip, fit: ChipFit, head: (&SharedString, bool), cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        let ink = match chip.stand {
            Some(Stand::Needs) => theme.warn,
            Some(Stand::Failed) => theme.danger,
            Some(Stand::Limit) => theme.warn,
            // The road to the computer is what is wrong, as with the chip of the computer that is being reconnected (`theme.warn`).
            Some(Stand::Link) => theme.warn,
            Some(Stand::Stopped) | None => theme.text_dim,
        };
        // Words have no shorter form: they are there, or the head has no room for them and the tile says it.
        let words = chip.text.as_deref().filter(|_| matches!(fit, ChipFit::Full | ChipFit::Ellipsis));
        let text_view = words.map(|text| div().min_w_0().truncate().child(SharedString::from(text.to_string())));
        let link = chip.stand == Some(Stand::Link);
        let name = if link { "pane-quiet" } else { "pane-state" };
        seen(with_head(
            probe::named(
                div()
                    .id((name, id))
                    .flex_none()
                    // The words of the link are longer than the ones of a state: they are not cut where those are.
                    .max_w(px(if link { 232.0 } else { 180.0 }))
                    .h(px(20.0))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .shaped(crate::design::Form::Round)
                    .bg(quiet.fill)
                    .text_size(px(11.0))
                    .font_weight(crate::theme::medium())
                    .text_color(ink)
                    .when(link, |this| {
                        this.cursor_pointer()
                            .lit_shaped(&theme, Lit::Button)
                            .tooltip(widgets::tip(tr!(crate::machines::RETRY_NOW), None, None, theme))
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                                cx.stop_propagation();
                                this.reconnect_now(cx);
                            }))
                    })
                    .children(text_view),
                move || format!("{name}-{id}"),
            ),
            head.0,
            head.1,
        ))
    }

    /// The word that says how many programs run in the pane (`2 running`), quietly, in the colour of a warning when they hold a gigabyte
    /// or more. It opens the card of the pane's programs, the same one as the line `Processes` of the pane's menu does (`pane-proc-N`).
    /// `head` is the head's band and whether the word is drawn while the pointer is not on it (`AtRest`).
    fn running_word(&self, id: PaneId, running: &Running, head: (&SharedString, bool), cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let quiet = design::quiet(&theme);
        // The card that the word has just opened, or the pane's own menu, is under the pointer's tooltip otherwise.
        let open = panes::pane_hud_popover() == Some(panes::PaneHudPopover::Processes(self.hud_key(id))) || self.pane_menu.as_ref().is_some_and(|menu| menu.pane == id);
        seen(with_head(
            probe::named(
                div()
                    .id(("pane-running", id))
                    .flex_none()
                    .h(px(20.0))
                    .px(px(8.0))
                    .flex()
                    .items_center()
                    .shaped(crate::design::Form::Round)
                    .cursor_pointer()
                    .bg(quiet.fill)
                    .lit_shaped(&theme, Lit::Button)
                    .text_size(px(11.0))
                    .font_weight(crate::theme::medium())
                    .text_color(if running.heavy { theme.warn } else { theme.text_dim })
                    .when(!open, |word| word.tooltip(widgets::tip_with(tr!(crate::words_running::PROCESSES.in_this_pane).to_string(), crate::figures::size_words(running.memory), theme)))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _: &MouseDownEvent, _, cx| {
                            cx.stop_propagation();
                            // The card's own press beside it comes first and has put it away already: the word was drawn with the card open, so
                            // it only shuts, and a toggle here would open the card again.
                            if open {
                                this.close_pane_card(id, cx);
                            } else {
                                this.open_pane_proc_popover(id, cx);
                            }
                        }),
                    )
                    .child(SharedString::from(running.words())),
                move || format!("pane-proc-{id}"),
            ),
            head.0,
            head.1,
        ))
    }

    /// The status dot still wakes the Thread without sending a message.
    fn asleep_chip(&self, id: PaneId, head: (&SharedString, bool), cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let menu_open = self.pane_menu.as_ref().is_some_and(|menu| menu.pane == id);
        let reason = self.slept_for(id).map_or_else(|| tr!(ASLEEP_TIP_MORE), super::asleep::Cause::words);
        let dot = div().id(("pane-asleep", id)).flex_none().size(px(ASLEEP_TARGET))
            .flex().items_center().justify_center().shaped(crate::design::Form::Round)
            .role(gpui_kit::Role::Button).aria_label(tr!("Wake this Thread"))
            .cursor_pointer().lit_shaped(&theme, Lit::Button)
            .when(!menu_open, |dot| dot.tooltip(widgets::tip(tr!("Asleep"), Some(reason), None, theme)))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                this.wake_thread(id, cx);
            }))
            .child(widgets::dot(theme.text_faint, 6.0));
        seen(with_head(probe::named(dot, move || format!("pane-asleep-{id}")), head.0, head.1))
    }

    /// Handles a mouse-down on a split divider between panes: a double-click (`click_count >= 2`)
    /// equalizes that split to `50/50` (`0.5`), whereas a single click begins dragging the divider.
    pub(super) fn divider_mouse_down(
        &mut self,
        path: Vec<bool>,
        axis: Axis,
        parent: Rect,
        click_count: usize,
        cx: &mut Context<Self>,
    ) {
        if click_count >= 2 {
            self.drag = None;
            if let Some(tab) = self.tabs.get_mut(self.active)
                && tab.root.reset_ratio(&path)
            {
                self.touch(cx);
                cx.notify();
            }
            return;
        }
        self.drag = Some(Drag { holds: vec![Held::new(path, axis, parent)], taps: 0 });
        cx.notify();
    }

    /// Handles a mouse-down on the point where dividers meet (`Layout::junctions`): a double-click gives every one of them the middle of its room again, a single click takes hold of all
    /// of them, and the pointer then pulls each along its own way (`drag_divider`).
    pub(super) fn junction_mouse_down(&mut self, held: Vec<Held>, click_count: usize, cx: &mut Context<Self>) {
        if click_count >= 2 {
            self.drag = None;
            if let Some(tab) = self.tabs.get_mut(self.active) {
                let mut moved = false;
                for divider in &held {
                    moved |= tab.root.reset_ratio(&divider.path);
                }
                if moved {
                    self.touch(cx);
                    cx.notify();
                }
            }
            return;
        }
        self.drag = Some(Drag { holds: held, taps: 0 });
        cx.notify();
    }

    /// The card of a pane as the layer draws it: a pane of the Browser kind is its own card (`browser_view::pane`), and every other is `render_pane`.
    pub(super) fn render_pane_card(
        &self, id: PaneId, rect: Rect, focused: bool, motion: Option<(Rect, &mut Vec<gpui_kit::AnyElement>)>,
        window: &Window, cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        if focused && let Some(room) = self.room_layer(&[(id, rect)], id, cx) {
            return room;
        }
        if self.is_browser_pane(id) {
            return self.render_browser_pane(id, rect, focused, window, cx);
        }
        // A window control belongs to the final row even while the pane below it is clipped or fading in.
        let over = motion.filter(|_| self.thread_files_head() == Some(id) || self.list_door_in_head(id));
        self.render_pane(id, rect, focused, over, window, cx).into_any_element()
    }

    /// The card of a pane, `rect` big and at `rect`'s corner (a card drawn at the corner of a box that is on its way, `zoom` and `split_motion`, is `rect` at the box's own corner).
    pub(super) fn render_pane(
        &self,
        id: PaneId,
        rect: Rect,
        focused: bool,
        over: Option<(Rect, &mut Vec<gpui_kit::AnyElement>)>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let head_rect = over.as_ref().map_or(rect, |(at, _)| *at);
        let theme = self.theme;
        let pane = &self.panes[&id];
        let shows_chat = pane.shows_chat();
        let bot = shows_chat.then(|| self.addressee_of(id, cx)).flatten();
        // The form it would be switched to, when the agent in the pane has both.
        let switch_to = self.form_to_switch_to(id, cx);
        // A pane that is being switched keeps its control, which goes back to the form the pane came from while the other form opens (it is
        // dimmed only where there is no way back, and a press then says that the form is still opening), and keeps the name its head said
        // before the press until that form has drawn (`switch_cover`): the shell that stands in for it meanwhile is nobody's business.
        let flight = self.flight_of(id, cx);
        let still_opening = flight.is_some_and(|flight| flight.says_still_opening());
        let no_way_back = flight.is_some_and(|flight| flight.dims_the_switch());
        // A Thread that was switched to is not held (it says who the agent is from its first frame), and while it is still on its way the control
        // stays, dimmed where there is no way back, so that it does not come in a moment later.
        let has_form_switch = forms::shows_form_switch(switch_to) || pane.held().is_some() || flight.is_some();
        let form_shown_is_chat = pane.form_shown_is_chat();
        let (heading, dir, exited, lost, reconnecting, status, process, asking) = {
            let terminal = pane.terminal.read(cx);
            (
                self.head_title(id, cx),
                crate::given_folders::head_place(terminal.short_dir(), &terminal.also_in()),
                terminal.exited,
                terminal.lost,
                // The head says that the link is picked up again by the same rule as the pill over the field (`Terminal::link_says`): not for a link that is back at once.
                terminal.link_says() == Some(crate::terminal::LinkWord::Mending),
                terminal.status.clone(),
                terminal.process.clone(),
                // A card that asks, over the field of the chat, is the one place that says the agent waits for the person: the chip and
                // the line of the header leave it to the card (the tab and the rail still say it with their dots). So they do for the card of a
                // Thread that did not open, which is the one thing that says it.
                shows_chat && terminal.chat().is_some_and(|log| log.asked().is_some() || crate::chat_states::did_not_open(log)),
            )
        };
        // Where the name is the name of the program (a shell that has said no title: `Terminal::heading`), the path of that program is what
        // resting on the name shows; where the pane is named by anything else the path says nothing of it.
        #[cfg(windows)]
        let program_path = pane
            .terminal
            .read(cx)
            .program_path()
            .filter(|path| crate::os_shell::profile::profile_name(path).as_deref() == Some(heading.as_str()))
            .map(str::to_string);
        #[cfg(not(windows))]
        let program_path: Option<String> = None;
        // The tile that the tab has for this pane (an agent's own, as the tab draws it, and a program's picture for a pane that has no
        // agent). It is made for the pane alone, so an agent has its logo here whatever the tab shows when it has more panes.
        let tile = mark::head_tile(self.badges(&[id], &self.agents(cx)).first(), process.as_deref());
        // How far the program in the pane says it has got (`OSC 9;4`): a bar of two points on the foot of the head, for a program that says it.
        let progress = pane.terminal.read(cx).progress();
        // An agent that does not say how it is, and why.
        let silence = self
            .silence_of(process.as_deref(), status.is_some(), pane.seen.is_some())
            .filter(|_| exited.is_none() && !lost);
        // What an agent in the pane says of itself: a word, in a colour.
        let said = match &status {
            Some(status) if status.state == AgentState::Working && pane.seen == Some(Seen::Asking) => {
                Some(("waiting", theme.warn))
            }
            Some(status) => Some(match status.state {
                AgentState::Working => ("working", theme.working()),
                AgentState::Waiting => ("waiting", theme.warn),
                AgentState::Done => ("done", theme.text_dim),
                AgentState::Error => ("failed", theme.danger),
            }),
            // One that says nothing is as its screen shows it.
            None => match pane.seen {
                Some(Seen::Working) => Some(("working", theme.working())),
                Some(Seen::Asking) => Some(("waiting", theme.warn)),
                None => None,
            },
        };
        let said = said.filter(|_| !asking);
        // A chat whose last turn did not end well says so in its chip and has no line: the feed under the header has the words.
        let ended = if shows_chat { pane.terminal.read(cx).chat().and_then(ended_badly) } else { None };
        let line_in_sight = pane.chat.as_ref().is_none_or(|chat| chat.read(cx).end_in_sight(cx));
        let (word, keeps_line) = ended_says(said.map(|(word, _)| word), ended, line_in_sight);
        let told_message = status.as_ref().and_then(|status| status.message.as_deref());
        let said = match limit_word(word, told_message) {
            Some("stopped") => Some(("stopped", theme.text_dim)),
            // A failure that is a limit is the amber of waiting and not the red of a failure (`limit_mark`).
            Some("limit") => Some(("limit", theme.warn)),
            _ => said,
        };
        // What the agent said it ended with, in the words a person reads it with (a stop is `Stopped`, and no mark of Markdown shows).
        let said_message = status
            .as_ref()
            .and_then(|status| status.message.as_deref())
            .and_then(head_sentence)
            .filter(|_| !asking && keeps_line);
        // The branch of the project it is in.
        let branch = pane.project.as_ref().and_then(|project| project.branch.clone()).filter(|_| exited.is_none() && !lost);
        // The helpers it has at work (its subagents).
        let helpers = status.as_ref().map_or(0, |status| status.subagents.iter().filter(|sub| !sub.done).count());
        // A program that looks like an agent, and is not known to be one.
        let suggestion = self.suggestion(id).filter(|_| exited.is_none() && !lost);
        // The head's own band: the head is drawn while the pointer is on it and not while the pointer is on the rest of the pane (`AtRest`). It is the
        // head's box and no other: the card under it is not in it, and neither is the bar's row beside the part of a head that stands in the row.
        let head_group = SharedString::from(format!("pane-head-{id}"));
        // The door of a hand-off, which is the name of the agent in the head: where there is one, and where it opens (design points, as
        // the rest of the head is: under the tile, a hair below the head).
        let door = self.head_name_is_door(id, cx);
        let door_at = self.head_door_at(id);
        // What the door says it does: in a Thread the name opens the list of agents the Thread can go on with; on an agent's own screen it is a hand-off.
        let door_words = if self.is_switchable_thread(id, cx) { tr!("Switch agent\u{2026}") } else { tr!("Hand off to\u{2026}") };
        // While a menu of this pane is open (its hand-off door or its head's menu) its tips would stand over the menu.
        let menu_open = self.pane_menu.as_ref().is_some_and(|menu| menu.pane == id);
        // The card of its programs or of its services hangs from the head too. With a menu or a card open the pointer is on that and not on the head,
        // which stays as it is meanwhile (`AtRest`), and its buttons wait for no group. The same holds while the pointer is on the room beside the head that the bar's buttons lie
        // over (`head_pointed_at`): that is the head to the eye, and the bar's buttons are drawn then.
        let thread = pane.chat.as_ref().filter(|_| shows_chat);
        let (call, share) = thread.map(|view| view.update(cx, |chat, cx| chat.header_media(cx))).unwrap_or_default();
        let live_media = call == Some(true) || share == Some(true);
        let held_open = self.head_held_open(id) || self.head_pointed_at(id);
        // The head of a card at the window's top that lies in the row of the window's own buttons comes and goes with that row, as one thing (his A1374: the buttons came for a pointer in the band and
        // the head's name and tools for a pointer on the head, so one was up while the other waited, and the menu of the head lost the buttons): while the row is in, wholly or on its way, the head is drawn
        // whole and its buttons wait for no group, as they do for a head that a menu holds (`top_room.rs` says how far in it is; the pointer's place is the row's, `reveal.rs`).
        let top_room = self.top_room_of(id);
        // Glass Threads keep their layout slot even when chrome hides. Follow the same
        // top-row fade without moving the Thread underneath.
        let row_reveal = if top_room.released {
            top_room.reveal
        } else if theme.glass && thread.is_some() && self.top_row_concealed() && !self.bar_at_foot()
            && self.layout.panes.iter().any(|(pane, rect)| *pane == id && rect.y <= design::GLASS_GUTTER + 0.5)
        {
            self.top_row_reveal()
        } else {
            0.0
        };
        let row_is_in = row_reveal > 0.0;
        let whole = held_open || row_is_in;
        // A head that the pointer's place does not light (`heads_still.rs`) has no group: its buttons wait for the name that no group has, so that the pointer on one of them brings it no face.
        let buttons = if whole {
            SharedString::from(controls::NO_GROUP)
        } else if self.heads_still.lights(id) {
            head_group.clone()
        } else {
            SharedString::from(controls::HELD)
        };
        // The problems in the list of the notices that this pane's `...` wears a dot for (`notices_list.rs`).
        let unseen_notices = self.notices_unseen_at(id);
        // Zoom: nothing for a pane that is alone in its tab, else whether this is the zoomed one.
        let zoom = self.zoom_state(id);
        // Float pane: the button stands where zoom's does (a pane with company), and is greyed with its reason where the pane cannot pop out.
        let float_why = self.float_hand(id).why_not();
        let wait = link_wait(&self.link_as_shown(cx));
        // What became of a pane that ended or lost its server is what its head says, and not a wait.
        let ended = ended_words(exited, lost, reconnecting, wait.as_ref().map(|(words, _)| words.as_str()), self.machine.as_deref());
        let ended_is_said = ended.is_some();
        // Its ink is how bad it is, as the list says the same state (`ended_ink`); the folder, a wait and a replay have the quiet ink of the line.
        let ended_tone = ended_ink(exited, lost, reconnecting, wait.map(|(_, ink)| ink)).filter(|_| ended_is_said);
        // While the pane's other form is on its way the head says so (`switch_wait`): the words in the place of the folder, the mark breathing and a line that sweeps under the head.
        let waiting = if ended.is_none() { self.switch_wait(id, cx) } else { None };
        // A pane that stands back in its tape says how far, in the place of the folder, unless it ended or waits for its other form.
        let replay_said = if ended_is_said || waiting.is_some() { None } else { self.replay_words(id, cx) };
        let replaying = replay_said.is_some();
        // What the quiet line says: where the pane is and its branch, then what the agent said last; or what became of the pane, or the wait, or the replay.
        let says_where = self.head_says_where(shows_chat);
        let mut words = quiet_words(
            ended.or_else(|| waiting.as_ref().map(|wait| wait.words.clone())).or(replay_said),
            place_beside(&heading, dir.filter(|_| says_where && bot.is_none())),
            branch.clone().filter(|_| says_where),
            said_message.clone(),
        );
        // The way out stands after the words, quieter still, where the head has room for it (the sentence is the first piece that a narrow head gives up).
        if let Some(hint) = waiting.as_ref().and_then(|wait| wait.hint) {
            words.sentence = Some(hint.to_string());
        }

        let drag_label = SharedString::from(heading.clone());
        let active_said = said.filter(|_| exited.is_none() && !lost);
        let active_helpers = if exited.is_none() && !lost { helpers } else { 0 };
        let dead = exited.is_some() || lost;
        let quiet = design::quiet(&theme);
        // What runs in the pane besides its shell: the word that says how many programs, after the state chip.
        let running = self.pane_running(id, rect.w, dead, cx);
        // The agent of a Thread was let go of while it was quiet: a quiet chip, and a press on it brings the agent back.
        let asleep = self.is_asleep(id, cx);
        let (chip, line) = self.pane_says(id, active_said.map(|(word, _)| state_of_word(word)), cx, |view| (view.chip(), view.line()));
        let stood = pane.terminal.read(cx).status_age().map_or(0, |age| age.as_secs());
        let found = self.limit_found_of(pane.terminal.read(cx), crate::limits::now());
        let chip = limit_chip(active_said.map(|(word, _)| word), told_message, chip, stood, found);
        let quiet_link = self.session.is_quiet() && !dead;
        let state = link_chip(quiet_link, dead).or_else(|| state_chip(active_said.map(|(word, _)| word), &chip, dead));
        // The pane's dot is the tile's: what the tab says of it, and that it ended when it did. What the head had no room for is the
        // tile's tooltip, with what the chip used to fold away.
        let tile_status = if dead { Some(mark::Status::Failed) } else { crate::notify::marks::keep(tile.status) };
        // The chip of a Terminal Manager's helpers: while one of them asks, the head is drawn whole at rest, as it is for a pane that asks itself (`roster_card.rs`).
        let roster = self.head_roster(id, cx).filter(|_| !dead);
        let helpers_ask = roster.is_some_and(|count| count.asking > 0);
        // What the head draws while the pointer is not on it: what asks the person, and nothing else (`AtRest`).
        let asks = Asks {
            dot: tile_status,
            chip: state.as_ref().and_then(|chip| chip.stand),
            asleep: asleep && !dead,
            notices: unseen_notices,
            ended: ended_is_said,
            switching: waiting.is_some(),
            open: held_open,
        };
        let asking = AtRest::of(asks);
        let asking = AtRest { who: asking.who || helpers_ask || replaying || live_media, words: asking.words || replaying, ..asking };
        // What is drawn is all of it while the row is in; what the pane ASKS stays what it asks (`head_asks`: a head that asks is not faded with the row, and is no box that waits for the pointer).
        let at_rest = if row_is_in { AtRest::of(Asks { open: true, ..asks }) } else { asking };
        // With `pane_head` hidden, a head that asks the person nothing is not drawn at all, not even under the pointer, and keeps its room (`pane_head_shows.rs`).
        let head_hidden = !live_media && self.head_is_hidden(id, asks, helpers_ask);
        // A card at the window's top gives its head's room back while the top row is concealed (`top_room.rs`): the head then lies over the card's first rows, drawn as far as the row is in and
        // wherever its pane asks the person for something, and it is no box for a press while it is not drawn, so the first line of the text is the text's.
        let head_asks = asking.who || asking.state || asking.asleep || asking.words || helpers_ask;
        let head_hidden = head_hidden || (top_room.released && top_room.reveal <= 0.0 && !head_asks && !held_open);
        // `pane_buttons_at_rest` (b3452): the head's tools stay in sight, faint, while the pointer is elsewhere, and come whole with the pointer on the head. Their pictures then wait for
        // no group, and the box that holds them (`controls`, below) is what is faint.
        let rests = tools_rest(self.config.pane_buttons_at_rest, whole, head_hidden);
        // The form switch and media controls have their own fills. Reveal the entire control,
        // keeping its place in the row, and leave a live Call or Share at full strength.
        let thread_tool = |button: gpui_kit::AnyElement, live: bool| {
            if whole || live {
                button
            } else if rests && live_media {
                tools_at_rest(div().flex_none().child(button), &head_group).into_any_element()
            } else {
                chip_with_head(button, &head_group, rests)
            }
        };
        let buttons = if rests { SharedString::from(controls::NO_GROUP) } else { buttons };
        let letters = |words: &Option<String>| words.as_deref().map_or(0, |words| words.chars().count());
        // What plugins put in the head: icons before its own buttons, as many as the head has room for (else the pane's menu has them).
        // The head draws what the person did not hide (`chrome_buttons`); the buttons of plugins that are hidden are lines of the pane's menu.
        let pane_hidden = self.config.pane_buttons();
        let hide = PaneHide::of(&pane_hidden);
        let (plugin_buttons, _): (Vec<_>, Vec<_>) =
            self.pane_plugin_buttons(id, cx).into_iter().partition(|button| !pane_hidden.has(&button.pane_probe()));
        // In a window in one row (`one_row.rs`) the head at the top left wears the room of the window's buttons and the two buttons the bar had first, and has that
        // much less room for its own words.
        let corner = self.corner_of_pane(id);
        let corner_taken = self.corner_taken(corner);
        // The head that carries the window's lines has the button for them in its right group (`window_door`) and, where it has the room, the button of Files and Changes before it
        // (`files_door`): that much less room for the rest.
        let (door_taken, files_door) = self.doors_taken(id, rect.w);
        let after_close = self.thread_files_head() == Some(id);
        let door_taken = if after_close { door_taken + super::one_row::END_DOOR_ROOM } else { door_taken };
        // With the list at the left the head of a pane at the top stands in the bar's row, over its card (`head_row.rs`): as tall as the row, and the bar's buttons at the right
        // end of the row take what they lie over from its width.
        let in_row = self.head_in_row(id, rect);
        // In the Glass of a Mac the head stays in its card and the bar's buttons stand over its right end: it is as much narrower (`head_row.rs`, `HeadRow::over`).
        let under_group = self.head_under_the_group(id, head_rect);
        let row_taken = in_row.map_or(0.0, |row| row.taken) + under_group;
        // What the head has of the pane that began this one (`helper_doors.rs`): the chip that goes to it, or the button that takes this one out of its tab.
        let doors = self.head_doors(id, cx);
        // The chip that a plugin put next to the title, if one did: the same on every head, and none in a window that shows another Computer.
        let place = self.place_chip();
        // The speaker of the scene that the Thread wears, where the scene has a sound.
        let speaker = self.head_speaker(id, cx);
        let width = (rect.w - corner_taken - door_taken - row_taken).max(0.0);
        // Keep the one-row Files toggle in place as the header is revealed. The header hides its contents as a unit.
        let ([call_width, share_width, inspector_width], media_width) = if thread.is_some() && (!head_hidden || files_door) {
            head_row::thread_tools(width, call, share, bot.is_some())
        } else {
            ([0.0; 3], 0.0)
        };
        let fit = header_fit_with(
            width - media_width,
            HeaderChips {
                heading_chars: heading_letters(bot.as_ref(), &heading),
                zoomed: zoom == Some(true),
                form: has_form_switch,
                state_chars: state.as_ref().map(|chip| letters(&chip.text)),
                running: running.is_some(),
                silence: silence.map(|silence| matches!(silence, rail::Silence::SetUp(_))),
                suggestion: suggestion.is_some(),
                zoomable: zoom.is_some(),
                folder_chars: letters(&words.place),
                branch_chars: letters(&words.branch),
                sentence_chars: letters(&words.sentence),
                manager: self.session.is_manager(id),
                door,
                find: self.head_has_find(id, cx),
                asleep: asleep && !dead,
                parent_chars: match &doors {
                    Some(Doors::Parent { name, .. }) => name.chars().count(),
                    _ => 0,
                },
                to_tab: doors == Some(Doors::ToTab),
                place_chars: place.as_ref().map(PlaceView::letters),
                hidden: hide,
                rename: self.can_rename_pane(id),
                reset: self.can_reset_terminal(id),
                roster_chars: roster.map(HelperCount::letters),
                sound: speaker.is_some(),
            },
            plugin_buttons.len(),
        );
        // The switch is one button that is called by the place it goes to, so the name of the other is not drawn.
        if !asleep || fit.asleep == ChipFit::Hidden {
            probe::forget_exact(&format!("pane-asleep-{id}"));
        }
        // The word that is not drawn is not where it was: a script that looks for it by its name finds nothing.
        if running.is_none() || fit.running == ChipFit::Hidden {
            probe::forget_exact(&format!("pane-proc-{id}"));
        }
        // The chip of a computer that does not answer is not where it was once the computer has answered, or the head has no room for it.
        if !quiet_link || fit.state == ChipFit::Hidden {
            probe::forget_exact(&format!("pane-quiet-{id}"));
        }
        if !has_form_switch || fit.form == ChipFit::Hidden {
            probe::forget_exact(&format!("pane-chat-{id}"));
            probe::forget_exact(&format!("pane-term-{id}"));
        }
        if fit.manager == ChipFit::Hidden {
            probe::forget_exact(&format!("pane-manager-{id}"));
        }
        // The chip of the helpers: where it is not drawn it is not where it was.
        if roster.is_none() || fit.roster == ChipFit::Hidden {
            probe::forget_exact(&format!("pane-roster-{id}"));
        }
        // The chip that goes to the Manager and the button that takes the pane out of its tab: where they are not drawn they are not where they were.
        if fit.parent == ChipFit::Hidden {
            probe::forget_exact(&format!("pane-parent-{id}"));
        }
        if fit.to_tab == ChipFit::Hidden {
            probe::forget_exact(&format!("pane-to-tab-{id}"));
        }
        // The chip of a plugin: where it is not drawn it is not where it was.
        if fit.place == ChipFit::Hidden {
            probe::forget_exact(&PlaceView::probe(id));
        }
        // The chip that offers to track a program: all of it, only its picture (which tracks), or nothing.
        if suggestion.is_none() || fit.suggestion == ChipFit::Hidden {
            probe::forget_exact(&format!("pane-track-{id}"));
        }
        if suggestion.is_none() || matches!(fit.suggestion, ChipFit::Hidden | ChipFit::Icon) {
            probe::forget_exact(&format!("pane-not-agent-{id}"));
        }
        if progress.is_none() {
            probe::forget_exact(&crate::progress_bar::name(id));
        }
        let buttons_full = fit.buttons == Buttons::Full;
        // A pane that has no company has no button to pop out, and the name of one it had is not where it was.
        if zoom.is_none() {
            probe::forget_exact(&format!("pane-float-{id}"));
        }
        // Buttons that are not drawn (no room, or the person hid them) are not where they were: a script that looks for them by their names
        // finds nothing. Their lines are in the pane's menu (`header_menu_rows`). The close button is drawn at every width, so it is not one of them.
        for (button, hid) in [
            ("zoom", hide.zoom),
            ("split-right", hide.split_right),
            ("split-down", hide.split_down),
            ("float", hide.float),
            ("rename", !(hide.rename_tool && self.can_rename_pane(id))),
            ("reset", !(hide.reset_tool && self.can_reset_terminal(id))),
        ] {
            if !buttons_full || hid {
                probe::forget_exact(&format!("pane-{button}-{id}"));
            }
        }
        // The buttons of plugins stand first, so that the head's own keep their places at its right edge. (A name that is not drawn is
        // not found: the window forgets every `pane-plugin-` name when it begins a frame.)
        let plugin_icons: Vec<gpui_kit::AnyElement> = if fit.plugins == ChipFit::Hidden {
            Vec::new()
        } else {
            plugin_buttons.iter().enumerate().map(|(at, button)| self.pane_plugin_button(id, at, button, buttons.clone(), cx)).collect()
        };
        // The head's right group, in one place for every pane: what a pane can do stands first (each shows while the pointer is on the head, or a
        // menu of it is open: the buttons stay where they are, and only their pictures come), then the switch between the Thread and the agent's
        // screen, then the `...`, then the close button. The `...` and the close button are drawn in every head, so the switch is always the third
        // from the right edge and the `...` the second, whatever else is drawn: the switch is never alone in the middle of the head and the `...`
        // does not move when a pane gains or loses its switch (build127, t4). The sign of Find is the first of the group, as it was.
        let find_sign = (fit.find != ChipFit::Hidden).then(|| self.find_sign(id, buttons.clone(), menu_open, cx));
        // The speaker of a scene that has a sound, after it; where it is not drawn it is not where it was.
        let sound_sign = speaker.filter(|_| fit.sound != ChipFit::Hidden).map(|speaker| self.sound_sign(id, buttons.clone(), menu_open, speaker, cx));
        if sound_sign.is_none() {
            probe::forget_exact(&format!("pane-sound-{id}"));
        }
        // A helper that stands beside its Manager has the way back to a tab of its own before the head's buttons, in words (`helper_doors.rs`).
        let to_tab_button = (doors == Some(Doors::ToTab) && fit.to_tab != ChipFit::Hidden)
            .then(|| chip_with_head(self.to_tab_button(id, menu_open, cx), &head_group, at_rest.rest));
        // A switch in progress keeps its way back to the original form.
        let switch_button = (has_form_switch && fit.form != ChipFit::Hidden).then(|| {
            self.form_switch(id, form_shown_is_chat, still_opening, no_way_back, menu_open, cx)
        });
        let (zoom_on, split_right_on, split_down_on, float_on) =
            (buttons_full && !hide.zoom, buttons_full && !hide.split_right, buttons_full && !hide.split_down, buttons_full && !hide.float);
        // The pencil is a tool that a person turned on (Customize View): it is where the pane can be renamed.
        let rename_on = buttons_full && hide.rename_tool && self.can_rename_pane(id);
        // And the one that makes a Terminal new, where the pane is one.
        let reset_on = buttons_full && hide.reset_tool && self.can_reset_terminal(id);
        // The window's own door: the head that carries the window's lines (the first head of a window in one row, which has no bar to have them) has a button of its own for them, first
        // in the group but for the door to Files and Changes (`files_door`; before the sign of Find), and the `...` of every head is the pane's menu (his A949k: one sign, one menu). It stands where the bar's `bar-more` stood and is
        // known to scripts by that name: the bar is not drawn in such a window, so the name is the head's alone.
        let window_door = self.window_door_drawn(id).then(|| {
            let door_group = if self.window_menu_is_live() { SharedString::from(controls::NO_GROUP) } else { buttons.clone() };
            let (asking, update, unseen) = (self.runs_asking(), self.update_mark_count() > 0, self.notices_unseen());
            let door = probe::named(
                controls::icon_button(("bar-more", id), assets::LIST, theme)
                    .chrome()
                    .shown_with(door_group.clone())
                    .opens_list(menu_open)
                    // The dot that the door wears says what it is in the line under its label, since the one row has no chip for it. A run that needs the person is named first, as its dot is (`window_door_dot`).
                    .when(!menu_open && asking == 0 && (update || unseen == 0), |btn| {
                        btn.tooltip(widgets::tip(tr!("Window menu"), update.then(|| tr!("Updates available")), None, theme))
                    })
                    .when(!menu_open && asking == 0 && !update && unseen > 0, |btn| {
                        btn.tooltip(widgets::tip_with(tr!("Window menu").to_string(), super::notices_list::menu_words(unseen), theme))
                    })
                    .when(!menu_open && asking > 0, |btn| btn.tooltip(widgets::tip_with(tr!("Window menu").to_string(), crate::manager::needs_you_words(asking), theme)))
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        // Under the door and clear of it (`opens_from.rs`), and not at the pointer, which is on the door's own lower half.
                        let at = this.head_menu_at(id, event.position());
                        this.open_header_actions(id, at, true, window, cx);
                    })),
                || "bar-more".to_string(),
            );
            // While a line of the menu is live the door wears a quiet dot: the one row has no bar to hold the update mark, and the first line of the door's menu opens its list.
            match self.window_door_dot(id, &door_group) {
                Some(dot) => div().relative().flex_none().child(door).child(dot).into_any_element(),
                None => door.into_any_element(),
            }
        });
        let files_door = (files_door || after_close).then(|| {
            // In one-row mode the first header carries the window toggle. Respect hidden chrome.
            let group = if after_close || (!self.top_row_concealed() && self.tab_shows_thread()) { controls::NO_GROUP.into() } else { buttons.clone() };
            let door = self.files_door(id, group, menu_open, cx);
            #[cfg(feature = "offscreen")]
            let door = self.files_probes(div().relative().flex_none().child(door), cx).into_any_element();
            door
        });
        let (files_door, end_files) = if after_close { (None, files_door) } else { (files_door, None) };
        // A list at the right edge that is out of the layout has its door at the right end of the head at the window's right end, after the head's own buttons (`list_door_in_the_head`).
        let list_door = self.list_door_in_the_head(id, buttons.clone(), menu_open, cx);
        let call_button = thread.filter(|_| call_width > 0.0).map(|view| ChatView::header_button(view, true, call_width, head_row::THREAD_BUTTON));
        let share_button = thread.filter(|_| share_width > 0.0).map(|view| ChatView::header_button(view, false, share_width, head_row::THREAD_BUTTON));
        // Files belongs to the window. Only Bot settings has a separate pane action.
        let inspector = bot.as_ref().filter(|_| inspector_width > 0.0).map(|_| {
            let open = self.assistants.sheet.is_some() || self.assistants.notes.card.is_some();
            let key = crate::keymap::live::chord_or("⌘I", "ctrl-i");
            let button = controls::icon_button(("pane-inspector", id), assets::SLIDERS_HORIZONTAL, theme)
                .chrome().boxed(inspector_width).selected(open)
                .when(!menu_open, |button| button.tip(tr!("Bot settings"), Some(key)))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle_thread_inspector(id, window, cx);
                }));
            probe::named(button, move || format!("pane-inspector-{id}"))
        });
        let controls = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(crate::design::rhythm::BETWEEN_BUTTONS))
            .when(rests, |tools| {
                let tools = tools.when(!live_media, |tools| tools_at_rest(tools, &head_group));
                probe::named(tools, move || format!("pane-tools-rest-{id}"))
            })
            .children(files_door)
            .children(window_door)
            .children(to_tab_button)
            .children(find_sign)
            .children(sound_sign)
            .children(plugin_icons)
            .when_some(zoom.filter(|_| zoom_on), |this, zoomed| {
                // A right press on the zoom button hides it: the wrapper takes the press that the button does not.
                this.child(div().flex_none().on_mouse_down(MouseButton::Right, self.hide_on_right_press("pane-zoom", cx)).child(self.zoom_button(id, zoomed, buttons.clone(), cx)))
            })
            .when(split_right_on, |this| {
                this.child(probe::named(
                    controls::icon_button(("pane-split-right", id), assets::SPLIT_RIGHT, theme)
                        .chrome()
                        .shown_with(buttons.clone())
                        .when(!menu_open, |btn| btn.tooltip(widgets::tip(tr!("Split right"), None, tip_keys("split-right", "\u{2318}D"), theme)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus_pane(id, window, cx);
                            this.split(Axis::Columns, window, cx);
                        }))
                        .on_mouse_down(MouseButton::Right, self.hide_on_right_press("pane-split-right", cx)),
                    move || format!("pane-split-right-{id}"),
                ))
            })
            .when(split_down_on, |this| {
                this.child(probe::named(
                    controls::icon_button(("pane-split-down", id), assets::SPLIT_DOWN, theme)
                        .chrome()
                        .shown_with(buttons.clone())
                        .when(!menu_open, |btn| btn.tooltip(widgets::tip(tr!("Split down"), None, tip_keys("split-down", "\u{21e7}\u{2318}D"), theme)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus_pane(id, window, cx);
                            this.split(Axis::Rows, window, cx);
                        }))
                        .on_mouse_down(MouseButton::Right, self.hide_on_right_press("pane-split-down", cx)),
                    move || format!("pane-split-down-{id}"),
                ))
            })
            .when(float_on && zoom.is_some(), |this| {
                this.child(probe::named(
                    controls::icon_button(("pane-float", id), assets::PIP, theme)
                        .chrome()
                        .shown_with(buttons.clone())
                        .disabled(float_why.is_some())
                        .when(!menu_open, |btn| match float_why {
                            // A reason is said whole, with the one thing to do: the tip of a name is cut to a line, and a sentence that is cut loses its end.
                            Some(why) => btn.tooltip(widgets::tip_of(why.to_string(), None, theme)),
                            None => btn.tooltip(widgets::tip(tr!("Float pane"), None, tip_keys("pop-out-pane", "\u{2303}\u{2318}P"), theme)),
                        })
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus_pane(id, window, cx);
                            this.toggle_float(id, window, cx);
                        }))
                        .on_mouse_down(MouseButton::Right, self.hide_on_right_press("pane-float", cx)),
                    move || format!("pane-float-{id}"),
                ))
            })
            .when(rename_on, |this| {
                this.child(probe::named(
                    controls::icon_button(("pane-rename", id), assets::PENCIL, theme)
                        .chrome()
                        .shown_with(buttons.clone())
                        .when(!menu_open, |btn| btn.tooltip(widgets::tip(tr!("Rename pane"), None, None, theme)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.start_pane_rename(id, window, cx);
                        }))
                        .on_mouse_down(MouseButton::Right, self.hide_on_right_press("pane-rename", cx)),
                    move || format!("pane-rename-{id}"),
                ))
            })
            .when(reset_on, |this| {
                this.child(probe::named(
                    controls::icon_button(("pane-reset", id), assets::UNDO, theme)
                        .chrome()
                        .shown_with(buttons.clone())
                        .when(!menu_open, |btn| btn.tooltip(widgets::tip(tr!("Reset terminal"), None, None, theme)))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.focus_pane(id, window, cx);
                            this.reset_pane_terminal(id, cx);
                        }))
                        .on_mouse_down(MouseButton::Right, self.hide_on_right_press("pane-reset", cx)),
                    move || format!("pane-reset-{id}"),
                ))
            })
            .children(switch_button.map(|button| thread_tool(button, still_opening)))
            .children(call_button.map(|button| thread_tool(button, call == Some(true))))
            .children(share_button.map(|button| thread_tool(button, share == Some(true))))
            .children(inspector.map(|button| thread_tool(button.into_any_element(), false)))
            .child(probe::named(
                controls::icon_button(("pane-move", id), assets::MORE, theme)
                    .chrome()
                    // The `...` of a pane that has a problem in the list of the notices stays where it is without the pointer, and wears a quiet dot (`notices_list.rs`).
                    .when(unseen_notices == 0, |btn| btn.shown_with(buttons.clone()))
                    .when(unseen_notices > 0, |btn| {
                        btn.child(probe::named(
                            div().absolute().top(px(4.0)).right(px(4.0)).child(widgets::dot(theme.waiting, 6.0)),
                            move || format!("pane-move-dot-{id}"),
                        ))
                    })
                    .opens_list(menu_open)
                    .when(!menu_open && unseen_notices == 0, |btn| btn.tooltip(widgets::tip(tr!("More"), None, None, theme)))
                    // The dot says what it is: the row of the menu that holds the problem, as that row is worded (`Notices (1)`).
                    .when(!menu_open && unseen_notices > 0, |btn| {
                        btn.tooltip(widgets::tip_with(tr!("More").to_string(), super::notices_list::menu_words(unseen_notices), theme))
                    })
                    .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        // The pane's menu on every head, the one that carries the window's lines too (his A949k): the right button on a head opens the same menu, and the window's
                        // lines have their own door (`window_door`). It stands under the `...` and clear of it (`opens_from.rs`); the right button's own menu stays at the pointer.
                        let at = this.head_menu_at(id, event.position());
                        this.open_header_actions(id, at, false, window, cx);
                    })),
                move || format!("pane-move-{id}"),
            ))
            // The last of the head, and in it at every width: a pane is not closed by two clicks and a search through a menu. The head at the right end of the row has the Board's cross in its place
            // while the Board is in front (`board_closes_here`): the one cross of the window.
            .child(if self.board_closes_here(id) {
                self.board_close(cx)
            } else {
                probe::named(
                    controls::icon_button(("pane-close", id), assets::CLOSE, theme)
                        .chrome()
                        .shown_with(buttons.clone())
                        // The one button of the head that ends the pane is named like its neighbours, with the key that does the same.
                        .when(!menu_open, |btn| btn.tip(tr!("Close pane"), keys_or("close-pane", "\u{2318}W")))
                        .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.request_close_pane(id, event.click_count() > 1, window, cx);
                        })),
                    move || format!("pane-close-{id}"),
                )
                .into_any_element()
            });
        // The chip of a chat that ended badly has no more to say of it than its word: the feed has the rest.
        let told = if keeps_line {
            line.clone()
        } else if word == Some("stopped") {
            tr!("Stopped").to_string()
        } else {
            chip.clone()
        };
        // Each chip is drawn with the head (`with_head`), and at rest only where it is what asks (`AtRest`).
        let state_view = state.filter(|_| fit.state != ChipFit::Hidden).map(|chip| self.state_chip_view(id, &chip, fit.state, (&head_group, at_rest.state), cx));
        let running_view = running.as_ref().filter(|_| fit.running != ChipFit::Hidden).map(|running| self.running_word(id, running, (&head_group, at_rest.rest), cx));
        let asleep_view = (asleep && !dead && fit.asleep != ChipFit::Hidden).then(|| self.asleep_chip(id, (&head_group, at_rest.asleep), cx));
        // Whose helper the pane is, when it has a tab of its own and its Manager stands in another: a press goes to the Manager (`helper_doors.rs`).
        let parent_view = match &doors {
            Some(Doors::Parent { manager, name }) if fit.parent != ChipFit::Hidden => {
                Some(chip_with_head(self.parent_chip(id, *manager, name, cx), &head_group, at_rest.rest))
            }
            _ => None,
        };
        // How many helpers a Terminal Manager has and how many ask: drawn with the head, and at rest while one asks.
        let roster_view = roster.filter(|_| fit.roster != ChipFit::Hidden).map(|count| self.roster_chip(id, count, &head_group, at_rest.rest || helpers_ask, cx));
        // What a plugin put next to the title: drawn with the head, and at rest where its tone asks for a look (a warning or a fault).
        let place_view = place.as_ref().filter(|_| fit.place != ChipFit::Hidden).map(|view| self.place_chip_view(id, view, (&head_group, at_rest.rest || view.asks), cx));
        // What the head had no room for is the tile's tooltip, with what the chip used to fold away.
        let shown = |on: ChipFit, words: &Option<String>| words.as_deref().filter(|_| on == ChipFit::Hidden).map(str::to_string);
        // A computer that does not answer is the first thing the tile says, with what the pane was doing when it last said.
        let tile_said = match (quiet_link, active_said) {
            (true, Some(_)) => Some(format!("{} \u{b7} {told}", tr!(NO_ANSWER))),
            (true, None) => Some(tr!(NO_ANSWER).to_string()),
            (false, Some(_)) => Some(told.clone()),
            (false, None) => None,
        };
        let tile_words = state_words(
            tile_said.as_deref(),
            shown(fit.folder, &words.place).as_deref(),
            shown(fit.branch, &words.branch).as_deref(),
            active_helpers,
            // What the head had no room to say of what runs is the tile's tooltip, as the folder and the branch are.
            running.as_ref().filter(|_| fit.running == ChipFit::Hidden).map(Running::words).as_deref(),
            shown(fit.sentence, &words.sentence).as_deref(),
        );
        // What the head had no room to say of the Thread that sleeps is the tile's tooltip as well.
        let tile_words = if asleep && !dead && fit.asleep == ChipFit::Hidden {
            [tile_words.as_str(), "asleep"].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join(" \u{b7} ")
        } else {
            tile_words
        };
        // A Thread with its live line up tells its work by that line, and the loader on its head's tile stands still (A829).
        let line_up = self.pane_line_up(id, cx);
        let place = widgets::Place::square(tabs::DISC);
        let (place, tint, face) = match &bot {
            Some(bot) => (
                widgets::Place { corner: design::Form::Round.corner(), ..place },
                widgets::Tint { rgb: self.space_tie(id, cx).map_or_else(|| mark::auto_rgb(&bot.name),
                    |tie| super::assistant_sheet::bot_colour(&tie.assistant, &bot.name)), chosen: true },
                super::assistant_identity::face(bot.avatar, &bot.name),
            ),
            None => (place, tile.tint, tile.face),
        };
        // The height, the padding and the gap of the head are the style's (`pane_style`, `design::pane_head`).
        let head_style = crate::design::pane_head();
        let header = div()
            .h(px(in_row.map_or(head_style.height, |row| row.row)))
            // In the bar's row the head is as wide as its card less what the bar's buttons lie over.
            .when_some(in_row, |head, row| head.w(px((rect.w - row.taken).max(0.0))))
            // The same in its card, inside the card's line on each side (`PANE_EDGE`).
            .when(under_group > 0.0, |head| head.w(px((rect.w - 2.0 * super::one_row::PANE_EDGE - under_group).max(0.0))))
            .flex_none()
            // The bar of a program's progress lies on its foot.
            .relative()
            .overflow_hidden()
            // Over its card the head begins where the card's border ends: the card's one point is not under it, so it is added, and the mark stands where it stood.
            .pl(px(corner.map_or(head_style.left, |corner| corner.pad) + if in_row.is_some() { super::one_row::PANE_EDGE } else { 0.0 }))
            .pr(px(head_style.right))
            .flex()
            .items_center()
            .gap(px(head_style.gap))
            // The band that the head and its buttons are drawn with (`AtRest`, `with_head`). A pointer that did not move does not light it: GPUI looks again at what lies under the pointer's last place
            // at every frame, so a pill that goes or a pane that moves under it would show a head for the frames before the card is gone (`heads_still.rs`, b4681). No group is none lit.
            .when(self.heads_still.lights(id), |head| head.group(head_group.clone()))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                    this.focus_pane(id, window, cx);
                }),
            )
            // The right button on the header opens the whole menu of the pane: it holds what the header does not show. The `...` of every head opens the same menu.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_header_actions(id, event.position, false, window, cx);
                }),
            )
            // The corner of a window in one row: the room of the window's buttons takes the window by, then the way back for the list and Sessions, before the
            // pane's own mark.
            .children(corner.and_then(|corner| self.corner_drag(corner)))
            .children(corner.map(|_| self.corner_buttons(cx)).into_iter().flatten())
            // The tile the tab has for the pane, before its name: an agent's own, or the picture of the program that runs in it, and how the
            // pane stands as its dot. Drawn with the head, and at rest where the pane asks the person for something (`AtRest`).
            .child(seen(with_head(
                probe::named(
                    div()
                        .id(("pane-head-tile", id))
                        .flex_none()
                        .when(bot.is_none(), |tile| Self::zooms_on_double_press(tile, id, cx))
                        .when(bot.is_some(), |tile| tile.cursor_pointer().on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                            cx.stop_propagation();
                            this.toggle_thread_inspector(id, window, cx);
                        })))
                        // Where the pane stands among the others of its tab, as a small picture under what the tile says (`pane_minimap.rs`); a pane that is alone has the words only.
                        .when(!menu_open, |this| match self.tile_tip(id, rect, &tile_words, theme) {
                            Some(card) => this.tooltip(card),
                            None if !tile_words.is_empty() => this.tooltip(widgets::tip_of(tile_words.clone(), None, theme)),
                            None => this,
                        })
                        // While the pane's other form is on its way the mark breathes (`switch_wait`), and the tile, the name and the words stay drawn meanwhile.
                        .when_some(waiting.as_ref().and_then(switch_wait::Wait::mark), |this, strength| this.opacity(strength))
                        .child(pane_ring::tile(place, tint, face, tile_status, theme, true, line_up, ("pane-head-mark", id))),
                    move || format!("pane-head-tile-{id}"),
                ),
                &head_group,
                at_rest.who,
            )))
            // What the pane is called is what it is picked up by: carried to another tab, or against another pane. It is one element,
            // known to scripts as `pane-drag-N` and as `pane-head-name-N` (what a click on the name will do is the second one's).
            .child({
                // A name that the head has no room for is not drawn, and with it goes the caret and the press of its door: the element that the pane is picked
                // up by stays (a script carries a pane by `pane-drag-N`) and takes what is left of the row, with nothing in it, so that the tile stands alone.
                let name_drawn = fit.name != ChipFit::Hidden;
                let door = door && name_drawn;
                if !door {
                    probe::forget_exact(&format!("pane-head-door-{id}"));
                }
                let text_max = if door { (fit.heading_max - NAME_CARET).max(20.0) } else { (fit.heading_max - NAME_SLACK).max(20.0) };
                let name = probe::named(
                    probe::named(
                        div()
                            .id(("pane-drag", id))
                            .min_w_0()
                            .max_w(px(fit.heading_max))
                            .when(!name_drawn, |name| name.flex_1())
                            // A control: it is picked up by, and for a hand-off it is pressed. The head centres it, so that its words stay where they were.
                            .h(px(controls::HIT))
                            .flex()
                            .items_center()
                            .when(door && bot.is_none(), |name| name.gap(px(2.0)))
                            .cursor_grab()
                            .when_some(program_path.filter(|_| bot.is_none() && !door && !menu_open), |name, path| name.tooltip(widgets::tip_of(path, None, theme)))
                            // The name of an agent that another agent could take the session from is the door of a hand-off: a click opens it
                            // under the head, and a small quiet caret after the words says so at rest (inside the name's own room, so the
                            // ellipsis leaves room for it).
                            .when(door, |name| {
                                // The words and the caret say who it is, not what a press on them does: the tooltip says it.
                                name.when(!menu_open, |name| name.tooltip(widgets::tip(door_words, None, None, theme))).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.open_head_door(id, door_at, window, cx);
                                }))
                            })
                            // A name that is no door has nothing to do with a press but be picked up (below): a double press on it is the head's (`head_press`).
                            .when(!door, |name| Self::zooms_on_double_press(name, id, cx))
                            .on_drag(DraggedPane { id, label: drag_label }, {
                                let this = cx.entity().downgrade();
                                move |carried, _, _, cx| park::ghost::take_up(&this, carried, theme, cx)
                            })
                            .when(name_drawn, |name| {
                                let has_subject = thread_subject(bot.as_ref(), &heading).is_some();
                                let name = name.when_some(bot.as_ref(), |name, bot| {
                                    // The title and caret keep the pane's drag and hand-off actions.
                                    let button = div()
                                        .id(("chat-addressee-page", id))
                                        .flex_none()
                                        .max_w(px(text_max))
                                        .truncate()
                                        .text_size(px(13.0))
                                        .font_weight(crate::theme::medium())
                                        .text_color(theme.text)
                                        .cursor_pointer()
                                        .role(gpui_kit::Role::Button)
                                        .aria_label(SharedString::from(bot.name.clone()))
                                        .child(SharedString::from(bot.name.clone()))
                                        .when(!menu_open, |button| {
                                            let facts = bot.role.iter().chain(&bot.project).cloned().collect();
                                            button.hoverable_tooltip(widgets::tip_stack_of(vec![(bot.name.clone().into(), None)], facts, None, theme))
                                        })
                                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                            cx.stop_propagation();
                                            this.toggle_thread_inspector(id, window, cx);
                                        }));
                                    name.child(probe::named(button, || "chat-addressee-name".to_string()))
                                });
                                name.when(has_subject, |name| {
                                    let title = if bot.is_some() { format!(" / {heading}") } else { heading };
                                    name.child(div()
                                        .min_w_0()
                                        .max_w(px(text_max))
                                        .truncate()
                                        .text_size(px(13.0))
                                        .font_weight(crate::theme::medium())
                                        .text_color(if focused && bot.is_none() { theme.text } else { theme.text_dim })
                                        .child(SharedString::from(title)))
                                })
                            })
                            .when(door, |name| {
                                name.child(probe::named(
                                    div()
                                        .flex_none()
                                        .when(bot.is_some(), |caret| caret.ml(px(2.0)))
                                        .flex()
                                        .items_center()
                                        .child(glyph(assets::CHEVRON_DOWN, controls::ICON_SMALL, theme.text_dim)),
                                    move || format!("pane-head-door-{id}"),
                                ))
                            }),
                        move || format!("pane-drag-{id}"),
                    ),
                    move || format!("pane-head-name-{id}"),
                );
                // The name is drawn with the head, and at rest where the pane asks the person for something: it stays with the dot and the chip.
                seen(with_head(name, &head_group, at_rest.who))
            })
            // Whose helper this pane is, when it stands in a tab of its own: the arrow and the name of its Manager, and a press goes there.
            .children(parent_view)
            // The person's word that this agent leads the panes it started: a small badge, which says nothing more.
            .when(fit.manager != ChipFit::Hidden, |this| {
                this.child(chip_with_head(self.manager_badge(id, fit.manager == ChipFit::Icon), &head_group, at_rest.rest))
            })
            // How many helpers it has and how many ask: a press opens the list of them (`roster_card.rs`).
            .children(roster_view)
            // What a plugin put next to the title (`ui.place.set`, `plugin_places.rs`).
            .children(place_view)
            // Said quietly, and a click puts the panes back.
            .when(zoom == Some(true) && fit.zoomed != ChipFit::Hidden, |this| {
                match fit.zoomed {
                    ChipFit::Full => this.child(chip_with_head(self.zoomed_chip(id, cx).into_any_element(), &head_group, at_rest.rest)),
                    ChipFit::Ellipsis | ChipFit::Icon => this.child(with_head(
                        probe::named(
                            div()
                                .id(("pane-zoomed", id))
                                .flex_none()
                                .h(px(18.0))
                                .px(px(if fit.zoomed == ChipFit::Icon { 5.0 } else { 7.0 }))
                                .flex()
                                .items_center()
                                .shaped(crate::design::Form::Round)
                                .cursor_pointer()
                                .bg(quiet.fill)
                                .map(|chip| crate::controls::fade_fill(chip, quiet.hover))
                                .text_size(px(11.0))
                                .text_color(theme.text_dim)
                                .tooltip(widgets::tip(tr!("Put the panes back"), None, tip_keys("zoom-pane", "\u{21e7}\u{2318}\u{21a9}"), theme))
                                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.toggle_zoom(id, window, cx);
                                }))
                                .when(fit.zoomed == ChipFit::Ellipsis, |chip| chip.child(tr!("Zoom\u{2026}")))
                                .when(fit.zoomed == ChipFit::Icon, |chip| chip.child(glyph(assets::MINIMIZE, controls::ICON_SMALL, theme.text_dim))),
                            move || format!("pane-zoomed-{id}"),
                        ),
                        &head_group,
                        at_rest.rest,
                    )),
                    ChipFit::Hidden => this,
                }
            })
            .children(state_view)
            .children(running_view)
            .children(asleep_view)
            .when_some(silence.filter(|_| fit.silence != ChipFit::Hidden), |this, silence| {
                let which = silence.agent();
                let is_setup = matches!(silence, rail::Silence::SetUp(_));
                let full_note = match silence {
                    rail::Silence::SetUp(_) => tr!("Can\u{2019}t see its state"),
                    rail::Silence::Restart(_) => tr!("Restart it to see its state"),
                };
                if fit.silence == ChipFit::Icon {
                    this.child(with_head(
                        div()
                            .id(("pane-silent", id))
                            .flex_none()
                            .h(px(20.0))
                            .px(px(5.0))
                            .flex()
                            .items_center()
                            .shaped(crate::design::Form::Round)
                            .bg(quiet.fill)
                            .when(is_setup, |chip| {
                                chip.cursor_pointer().on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.set_up_pane(id, cx);
                                }))
                            })
                            .when(is_setup, |chip| {
                                chip.tooltip(widgets::tip_with(full_note.to_string(), tr_f!("Set up {}", which.title()), theme))
                            })
                            .when(!is_setup, |chip| chip.tooltip(widgets::tip(full_note, None, None, theme)))
                            .child(glyph(assets::ALERT, controls::ICON_SMALL, theme.warn)),
                        &head_group,
                        at_rest.rest,
                    ))
                } else {
                    let note = match (fit.silence, silence) {
                        (ChipFit::Ellipsis, rail::Silence::SetUp(_)) => tr!("State\u{2026}"),
                        (ChipFit::Ellipsis, rail::Silence::Restart(_)) => tr!("Restart\u{2026}"),
                        _ => full_note,
                    };
                    let button_label = if fit.silence == ChipFit::Ellipsis {
                        tr!("Set up").to_string()
                    } else {
                        tr_f!("Set up {}", which.title())
                    };
                    this.child(with_head(
                        div()
                            .id(("pane-silent", id))
                            .flex_none()
                            .h(px(20.0))
                            .pl(px(8.0))
                            .pr(px(if is_setup { 3.0 } else { 8.0 }))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .shaped(crate::design::Form::Round)
                            .bg(quiet.fill)
                            .text_size(px(11.0))
                            .font_weight(crate::theme::medium())
                            .text_color(theme.warn)
                            .when(fit.silence == ChipFit::Ellipsis, |chip| chip.tooltip(widgets::tip(full_note, None, None, theme)))
                            .child(note)
                            .when(is_setup, |this| {
                                // Named, so that a script presses it as a person does (`ctl pane-set-up-1`): a scene shows the pill of a quiet Droid before and after.
                                this.child(probe::named(
                                    widgets::pill(
                                        ("pane-set-up", id),
                                        15.0,
                                        primary_colours(&theme),
                                    )
                                        .px(px(7.0))
                                        .text_size(px(11.0))
                                        .font_weight(crate::theme::medium())
                                        .child(SharedString::from(button_label))
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                            cx.stop_propagation();
                                            this.set_up_pane(id, cx);
                                        })),
                                    move || format!("pane-set-up-{id}"),
                                ))
                            }),
                        &head_group,
                        at_rest.rest,
                    ))
                }
            })
            .when_some(suggestion.filter(|_| fit.suggestion != ChipFit::Hidden), |this, program| {
                let track = program.clone();
                if fit.suggestion == ChipFit::Icon {
                    this.child(with_head(
                        probe::named(
                            div()
                                .id(("pane-looks", id))
                                .flex_none()
                                .h(px(20.0))
                                .px(px(5.0))
                                .flex()
                                .items_center()
                                .shaped(crate::design::Form::Round)
                                .cursor_pointer()
                                .bg(quiet.fill)
                                .tooltip(widgets::tip(tr!("Looks like an agent"), Some(tr!("Track it")), None, theme))
                                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.teach(&track, id, cx);
                                }))
                                .child(glyph(assets::BOT, controls::ICON_SMALL, theme.text_dim)),
                            move || format!("pane-track-{id}"),
                        ),
                        &head_group,
                        at_rest.rest,
                    ))
                } else {
                    let note = if fit.suggestion == ChipFit::Ellipsis { tr!("Agent\u{2026}") } else { tr!("Looks like an agent") };
                    this.child(with_head(
                        div()
                            .id(("pane-looks", id))
                            .flex_none()
                            .h(px(20.0))
                            .pl(px(8.0))
                            .pr(px(3.0))
                            .flex()
                            .items_center()
                            .gap(px(5.0))
                            .shaped(crate::design::Form::Round)
                            .bg(quiet.fill)
                            .text_size(px(11.0))
                            .font_weight(crate::theme::medium())
                            .text_color(theme.text_dim)
                            .when(fit.suggestion == ChipFit::Ellipsis, |chip| chip.tooltip(widgets::tip(tr!("Looks like an agent"), None, None, theme)))
                            .child(note)
                            // Both are known by a name to a script (`ctl pane-track-1`): where the chip stands depends on the width of the head.
                            .child(probe::named(
                                div().flex_none().child(
                                    widgets::pill(
                                        ("pane-track", id),
                                        15.0,
                                        primary_colours(&theme),
                                    )
                                        .px(px(7.0))
                                        .text_size(px(11.0))
                                        .font_weight(crate::theme::medium())
                                        .child(tr!("Track"))
                                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                                            cx.stop_propagation();
                                            this.teach(&track, id, cx);
                                        })),
                                ),
                                move || format!("pane-track-{id}"),
                            ))
                            .child(probe::named(
                                div().flex_none().child(
                                    round_button(("pane-not-agent", id), assets::CLOSE, theme, 17.0).on_click(
                                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                                            cx.stop_propagation();
                                            this.not_an_agent(&program, cx);
                                        }),
                                    ),
                                ),
                                move || format!("pane-not-agent-{id}"),
                            )),
                        &head_group,
                        at_rest.rest,
                    ))
                }
            })
            // The quiet line: where the pane is and its branch, as bright as the name is dim or bright (both follow the focus), then what the
            // agent said last, quieter still. What had no room is the tile's tooltip. A pane that ended says what became of it here. It is
            // drawn with the head, and at rest only where what it says is what became of the pane or what it waits for (`AtRest`).
            .child({
                let place = [
                    words.place.as_deref().filter(|_| fit.folder != ChipFit::Hidden),
                    words.branch.as_deref().filter(|_| fit.branch != ChipFit::Hidden),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" \u{b7} ");
                // In a Thread whose folder is on a branch or in a worktree the folder and the branch are the door to its Branch view (the line under the card held that chip once), the tip says
                // where it runs and how its pull request stands, and the dot of the pull request, where it has one, stands after them. The line still comes with the head and goes with it.
                let door = self
                    .panes
                    .get(&id)
                    .filter(|pane| pane.shows_chat() && waiting.is_none() && !place.is_empty() && words.branch.is_some())
                    .and_then(|pane| pane.chat.as_ref())
                    .and_then(|chat| chat.read(cx).where_door_of(self.where_of(id), self.branch_chip_of(id), self.switching_in(id), cx))
                    .filter(|door| door.opens);
                if door.is_none() {
                    probe::forget_named("chat-where");
                    probe::forget_named("chat-above-branch");
                }
                with_head(
                    div()
                        .id(("pane-head-line", id))
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(12.0))
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(px(12.5))
                        // The window has no title bar of its own to take it by: in one row the free part of a head in the top row does it, as the bar's did, and a double press on it is the
                        // window's (the system's title bar action). On any other head it is the head's (`head_press`).
                        .when(self.heads_the_window(id), crate::caption::drags_the_window)
                        .when(!self.heads_the_window(id), |line| Self::zooms_on_double_press(line, id, cx))
                        .when(!place.is_empty(), |line| {
                            let ink = ended_tone.map_or(if focused { theme.text_dim } else { theme.text_faint }, |tone| tone.of(&theme));
                            let said = div().min_w_0().truncate().text_color(ink).child(SharedString::from(place));
                            // While the pane's other form is on its way these are the words of the wait, which a script reads as it read the card's (`switch-cover-card`).
                            if waiting.is_some() {
                                return line.child(probe::named(said, || "switch-cover-card".to_string()));
                            }
                            let Some(door) = door.clone() else {
                                return line.child(said);
                            };
                            let button = div()
                                .id(("pane-where", id))
                                .min_w_0()
                                .h(px(crate::controls::HIT))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .cursor_pointer()
                                .hover(move |style| style.text_color(theme.text))
                                .when(!menu_open, |button| button.tooltip(widgets::tip_with(door.path.clone(), door.more.clone(), theme)))
                                .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    let from = gpui_kit::Bounds::new(event.position(), gpui_kit::size(px(0.0), px(0.0)));
                                    this.branch_open(id, from, window, cx);
                                }))
                                .child(said)
                                // The lines that the offer to commit reads, in the colours of the Changes card, after the branch.
                                .children(door.lines.and_then(|(added, removed)| super::card::counts_text(Some(&crate::diff::Count { added, removed, binary: false }), theme)))
                                .children(door.tone.map(|tone| widgets::dot(crate::chat_ui::branch_dot(tone, theme), 6.0).flex_none()));
                            // While a switch of branch runs in the folder the words dim and come back, so that the wait is seen.
                            // The chain keeps the names that it had in the line under the card, both of them: it is the same control, moved.
                            let button = probe::named(probe::named(button, || "chat-where".to_string()), || "chat-above-branch".to_string());
                            if door.busy {
                                return line.child(widgets::waiting(probe::named(button, || "chat-where-busy".to_string()), "chat-where-wait"));
                            }
                            line.child(button)
                        })
                        .when_some(words.sentence.clone().filter(|_| fit.sentence != ChipFit::Hidden), |line, sentence| {
                            let said = div().flex_1().min_w_0().truncate().text_color(theme.text_faint).child(SharedString::from(sentence));
                            // While the pane's other form is on its way this is the way out that the head says after the words, which a script reads (`switch-cover-hint`).
                            line.child(if waiting.is_some() { probe::named(said, || "switch-cover-hint".to_string()) } else { said })
                        })
                        .map(|line| probe::named(line, move || format!("pane-head-line-{id}"))),
                    &head_group,
                    at_rest.words,
                )
            })
            // The buttons stand in a box that hears the pointer come and go (`heads_still::on_tools`): a button says its own tip and the head's card does not come over it.
            .child(
                div()
                    .id(("pane-tools", id))
                    .flex_none()
                    .flex()
                    .items_center()
                    .on_hover(cx.listener(move |this, on: &bool, _, cx| {
                        if this.heads_still.on_tools(id, *on) {
                            cx.notify();
                        }
                    }))
                    // Window doors remain visible when the pane tools dim or stop following the pointer.
                    .gap(px(design::rhythm::BETWEEN_BUTTONS))
                    .child(controls)
                    .children(end_files.map(|door| div().flex_none()
                        .ml(px(design::rhythm::BETWEEN_GROUPS - design::rhythm::BETWEEN_BUTTONS)).child(door)))
                    .children(list_door),
            )
            .when_some(progress, |head, (shown, since)| head.child(crate::progress_bar::bar(shown, since, id, &theme)))
            // The line that sweeps along the foot of the head while the pane's other form is on its way (`switch_wait`).
            .when_some(waiting.as_ref(), |head, wait| head.child(switch_wait::line(wait, &theme)));
        // What a program that paints the whole edge of its screen in one colour makes of the pane's card (`match_program_background`, `ground`):
        // the padding and the head take that colour, unless the words of the head could not be read on it, or the head's own switch is off
        // (`match_program_head`), and then the head keeps the pane's own (a white editor in a dark window has a dark head).
        let ground = self.card_ground(id, cx);
        let ground_keys = crate::ground::Keys::of(&self.config.terminal);
        let head_keeps_card = ground.is_some_and(|colour| !crate::ground::head_wears(&ground_keys, &theme, colour));
        // Round at all four corners, or on a sheet only at the corners that are the sheet's (`sheet_look`).
        let shape = self.card_shape(id);
        let head_focus = self.card_stop_handle(&format!("pane-head-{id}"), cx);
        // What the pane says of itself is on a card that comes when its head is rested on (what a child of the head has a tip of, the tile, the name and the buttons, says that instead),
        // and stays for a link to be clicked: the card of its tab, for this pane alone (`pane_card`). Never while the pane's menu or a card that its head opened is up, and never while the pointer is
        // on a button: a head says one thing at a time. Both were ready under a pointer that rested on `...`, the button's plain tip was the one drawn, and the press took that tip away and
        // showed the big card for the moment before the menu came (his A1223a, «сначала ... маленькая форма, а потом большая»).
        let card_open = panes::pane_hud_popover().is_some_and(|open| *open.key() == self.hud_key(id));
        let on_a_button = self.heads_still.on_a_button(id);
        // Nor while the pane's own bar of the find is up: it stands under the head, where the card hangs, and the card (320 points wide, at the pointer) lay over its field and its buttons.
        let find_open = self.find_is_open_in(id, cx);
        // It hangs `OPENS_CLEAR` under the head's tools and not a point under the pointer, where it lay over the first of them (b4483, `strip_card::hung_from_head`).
        let card = (!menu_open && !card_open && !on_a_button && !find_open)
            .then(|| self.pane_card(id, cx))
            .flatten()
            .map(|card| super::strip_card::hung_from_head(card, super::opens_from::head_edge(head_rect), (crate::scale::px(head_rect.x), crate::scale::px(head_rect.right()))));
        let header = probe::named(
            controls::key_stop(
                    header
                        // A head over the first rows of its card (`top_room.rs`) has its fill as a scrim under it (`head_scrim`, below), and none of its own.
                        .when_some(
                            match (head_keeps_card, top_room.released) {
                                (true, false) => Some(theme.card),
                                _ => None,
                            }
                            .filter(|_| in_row.is_none() && !theme.glass),
                            |header, fill| header.rounded_tl(px(shape.radii.top_left)).rounded_tr(px(shape.radii.top_right)).bg(fill),
                        )
                        .id(("pane-head", id))
                        // GPUI says on a move of the pointer that it is now on the head or has left it, which is how the head under the pointer is known (`heads_still.rs`, b4681).
                        .on_hover(cx.listener(move |this, on: &bool, _, _| this.heads_still.onto(id, *on)))
                        .when_some(card, |head, card| head.hoverable_tooltip(card)),
                &head_focus,
                SharedString::from(format!("pane-head-{id}")),
                &theme,
            ),
            move || format!("pane-head-{id}"),
        );
        let header = header.when(bot.is_some(), |head| probe::named(head, || "chat-addressee".to_string()));
        // Glass Threads keep their slot. A local hover can light the head even when there
        // is no sliding row. The same still-pointer rule guards the controls and their veil.
        let pointer = window.mouse_position();
        let hovered = !top_room.released && self.heads_still.lights(id) && window.is_window_hovered()
            && pointer.x >= px(head_rect.x) && pointer.x < px(head_rect.right() - under_group)
            && pointer.y >= px(head_rect.y) && pointer.y < px(head_rect.y + head_style.height);
        let head_shown = if head_hidden || in_row.is_some() {
            0.0
        } else if head_asks || (hovered && !row_is_in) {
            1.0
        } else {
            row_reveal
        };
        let body = self.pane_body_with_veil(id, rect, focused, top_room.released, head_shown, cx);
        // A pane that is not in front is faded when the settings say so (`pane_fade`): its frame, head and tone by `surface` here, what it holds by
        // `content` in `pane_body`. A pane that is not faded, which is every pane by default, is drawn as it always was: the same colours, no layer.
        let fade = self.fades.of(id, widgets::now());
        let clear = 1.0 - fade.surface;
        let header = header.when(fade.surface > 0.0, |head| head.opacity(clear));
        // A head that asks stays whole while the other heads fade with the row.
        let header = header.when(row_is_in && !head_asks && row_reveal < 1.0, |head| head.opacity(clear * row_reveal));
        let header = header.when(head_hidden, |head| head.invisible());
        // The Board lies over everything under the bar and leaves the bar's own row uncovered, and a card that stands up into that row (the Glass of a Mac, a head over the panes) showed its fill, its line and its lift there as a box
        // on the Board's ground (b3088 (4), `04_A853_board_open_on_glass_light.png`): while the Board is open the card is faded out wholly, as a pane is that the settings fade, and it is as it was the frame after the Board is put away (`end_overview`).
        let fade = if self.overview.is_some() { pane_fade::Fade { surface: 1.0, ..fade } } else { fade };
        let clear = 1.0 - fade.surface;

        // In the bar's row the head is a box over the card (`head_row.rs`). In its card it takes the first `head_style.height` of the column, as a box that is empty, and is itself PAINTED LAST of what the card
        // holds but for the zones of a drop and the naming card: a Thread's scene is laid over the whole card, the band of the head included (`Plan::on_card`), and a head that was the first child was painted
        // under the scene's pictures while its buttons still took the pointer (b4679). Where the head is in the column and where it is painted are two things.
        // A Glass head shades the wallpaper continuously from the top of the card (y = 0)
        // whether hovering the header or reading scrolled content at rest, avoiding any
        // horizontal step at the bottom of the reserved header band.
        // When the Terminal uses the whole card its first line sits under the title.
        // Cover that line during reveal without resizing the Terminal or moving its cursor.
        let head_scrim = if theme.glass && !top_room.released {
            let (ink, head_peak) = chrome_scrim::veil_ink(&theme, chrome_scrim::HEAD_VEIL);
            let (_, rest_peak) = chrome_scrim::veil_ink(&theme, chrome_scrim::REST_VEIL);
            let chat = (shows_chat && in_row.is_none()).then(|| pane.chat.clone()).flatten();
            let base_peak = head_peak * head_shown * clear;
            let rest_scale = rest_peak * clear;
            (base_peak > 0.0 || (chat.is_some() && rest_scale > 0.0)).then(|| {
                design::veil_with(ink, head_style.height + 28.0, move |cx| {
                    let rest = chat.as_ref().map_or(0.0, |c| c.read(cx).top_scroll_veil(cx)) * rest_scale;
                    base_peak.max(rest)
                })
            })
        } else {
            (head_shown > 0.0 && top_room.released).then(|| {
                let shown = clear * head_shown;
                let fill = ground.filter(|_| !head_keeps_card).unwrap_or_else(|| self.head_over_fill());
                let whole = (head_style.height - top_room::HEAD_FADE_LAP).max(0.0);
                fullscreen_host::scrim(fill, whole, top_room::HEAD_FADE, false).opacity(shown).into_any_element()
            })
        };
        let (room, inside, above) = match in_row {
            Some(_) => (None, None, Some(header)),
            None => {
                let room = (!top_room.released).then_some(div().h(px(head_style.height)).flex_none());
                if let Some((at, heads)) = over {
                    // Move the existing header out of the animation mask. Its hit targets, hover and reveal
                    // stay together, and the body still gets its final size just once.
                    let edge = super::one_row::PANE_EDGE;
                    heads.push(header.absolute().left(px(at.x + edge)).top(px(at.y + edge))
                        .w(px((at.w - 2.0 * edge - under_group).max(0.0))).into_any_element());
                    (room, None, None)
                } else {
                    (room, Some(header.absolute().top_0().left_0().when(under_group <= 0.0, |head| head.right_0())), None)
                }
            }
        };
        // Every card has its line on all four sides and a round corner at all four corners, wherever it stands (`one_surface.rs`).
        // The corner bends continuously, as Rex Beta's do, and a box of GPUI can only be round: the box keeps the card's place, room and lift (what it holds is clipped by the box inside it, `held`), and its fill and its line are the two skins
        // (`design::skin`), the fill as the first child, under what the card holds, and the line as the last, over it, as a box paints them. The box says its border and no colour for it, and no fill.
        // The card of the Glass lies on the window's ground, so it is filled with what the ground leaves of its share (`card_on_ground`), and a pane hides what the table says (`fix412`).
        // The line that was chosen (`focus_border`) is drawn over the panes; the pane's own border is the faint one of every pane then.
        // A pane of a sheet (`sheet_look`) has the corners that are the sheet's and neither a line nor a lift of its own: the sheet lays one of each round the whole.
        let skin = shape.skin().over_the_border(gpui_kit::px(1.0));
        // A card shows what is in it and nothing past its edge: a Thread that is given less room than its card and its field ask for (a sign-in card has its least height) is
        // cut at the card and is not drawn over the card below (fix390, A790). A glide's box clips the same way (`split_motion::slide_card`). The box that clips is the one inside the card's point of
        // border and not the card's own: a renderer that clips at the padding edge (GPUI Fast, the one that ships) would clip the card's line, which lies over the border, away with it (his A1085g).
        let held = sheet_look::rounded_by(div().flex().flex_col().flex_1().min_h_0().overflow_hidden(), sheet_look::inside_the_border(shape.radii))
            .when_some(pane.flash, |this, flash| {
                let glow = sheet_look::rounded_by(div().absolute().top_0().left_0().size_full(), shape.radii)
                    .border_2()
                    // accent: transient — the edge of the flash or drop zone over a pane
                    .border_color(theme.accent)
                    // accent: transient — the tint of the flash or drop zone over a pane
                    .bg(theme.accent.opacity(0.07));
                if cx.reduce_motion() {
                    // A flash that moves is no use to someone who asked for
                    // less of that: it stays, still, for as long as it lasts.
                    this.child(glow.opacity(0.7))
                } else {
                    this.child(glow.with_animation(
                        ("bell", flash),
                        Animation::new(FLASH).with_easing(|delta| 1.0 - widgets::Motion::leave(delta)),
                        |glow, delta| glow.opacity(delta.clamp(0.0, 1.0)),
                    ))
                }
            })
            .when_some(thread.cloned(), |card, chat| {
                card.capture_key_down(cx.listener(move |this, event: &gpui_kit::KeyDownEvent, window, cx| {
                    let keys = &event.keystroke;
                    if keys.key == "i" && crate::keymap::windows::secondary_alone(&keys.modifiers)
                        && chat.read(cx).inspector_key_available(window, cx)
                    {
                        cx.stop_propagation();
                        if !event.is_held { this.toggle_thread_inspector(id, window, cx); }
                    }
                }))
            })
            .children(room)
            .children(body)
            .children(head_scrim)
            .children(inside)
            // While a pane is carried: where it would go if it were dropped against an edge of this one.
            .children(self.drop_zones(id, rect, cx))
            // While a row of an earlier session is carried: the pane takes it, and the session goes back here (`session_drop`).
            .children(self.session_drop_zone(id, cx))
            // The card that the pane's name is typed in, under its head (`pane_names.rs`).
            .children(self.pane_naming_card(id, rect, in_row.map_or(head_style.height, |_| 0.0), cx));
        let card = sheet_look::rounded_by(div().flex().flex_col().border_1(), shape.radii)
            // A card of the Glass of a Mac casts nothing: Rex's is a fill and, in Dark, a line. Classic keeps its lift.
            .shadow(pane_fade::lift(&theme, fade.surface))
            // A pane of a sheet has none of its own: the sheet lays the one lift under the whole of it (`sheet_look::sheet_under`).
            .when(!shape.alone, |card| card.shadow(Vec::new()))
            .child(skin.fill(ground.unwrap_or(theme.card_on_ground()).opacity(clear)).element())
            .child(held)
            .when(shape.alone, |card| card.child(skin.ring(self.card_edge(focused).opacity(clear), gpui_kit::px(1.0)).element()));
        let outer = match in_row {
            None => card.id(("pane", id)).absolute().left(px(rect.x)).top(px(rect.y)).w(px(rect.w)).h(px(rect.h)),
            // The head stands over the card, in the bar's row: the box that holds both is the row taller and begins at the window's top edge, and the card fills what is under the head.
            Some(row) => div()
                .id(("pane", id))
                .absolute()
                .left(px(rect.x))
                .top(px(rect.y - row.row))
                .w(px(rect.w))
                .h(px(rect.h + row.row))
                .flex()
                .flex_col()
                .children(above)
                .child(card.flex_1().min_h_0()),
        };
        // Focus follows the mouse (`hover_focus`): only when the setting is on does a pane listen to the pointer at all.
        outer.when(self.config.focus_follows_mouse, |this| {
            this.on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, window, cx| {
                this.pointer_over_pane(id, (f32::from(event.position.x), f32::from(event.position.y)), window, cx);
            }))
        })
    }

    /// What lies under a pane's head, as the split's pane and a float both draw it (`build81`: a float is the pane's own view in another
    /// frame): the body, which is the terminal's view or the Thread with the notes, the veil and the cards over it, and the prompt bar
    /// under it.
    pub(super) fn pane_body(&self, id: PaneId, rect: Rect, focused: bool, released: bool, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        self.pane_body_with_veil(id, rect, focused, released, 0.0, cx)
    }

    fn pane_body_with_veil(&self, id: PaneId, rect: Rect, focused: bool, released: bool, head_shown: f32, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let pane = &self.panes[&id];
        let shows_chat = pane.shows_chat();
        // A head that lies over the body's first rows (`top_room.rs`) covers the band that this says; what hangs at the top of the body begins under it.
        let band = top_room::head_band(released, self.head_in_card(id, rect));
        // The backdrop of a Thread lies over its card with the card's own corners: round at all four on a card and on a sheet only at the corners that are the sheet's (`ChatView::set_card_radii`).
        // Its bar of the find begins under the head: the band less what the Thread's own room at the top already is (`THREAD_ROOM`).
        if let Some(chat) = &pane.chat {
            let radii = self.card_radii(id);
            let clear = (band - THREAD_ROOM.1).max(0.0);
            chat.update(cx, |chat, cx| {
                chat.set_card_radii(radii, cx);
                chat.set_head_clear(clear, cx);
                chat.set_head_veil(head_shown, cx);
            });
        }
        // The find bar of a terminal floats at the top of the body, and begins under the same band.
        if let Some(find) = pane.view.read(cx).find.clone().filter(|_| !shows_chat) {
            find.update(cx, |find, cx| find.set_clear(band, cx));
        }
        let layer = self.switch_layer(id, cx);
        let stands_back = self.replay_stands_back(id, cx);
        let banner = self.link_banner(id, cx);
        // A computer's link that dropped has its own card over the pane; a pane that ended or lost its server has the one under it (`pane_ended_card`).
        let linked = banner.is_some();
        let dead = {
            let terminal = pane.terminal.read(cx);
            terminal.exited.is_some() || terminal.lost
        };
        // The body of a pane that is carried is half as clear (its head, which is what is held, is not), and one that is faded (`pane_fade`) is as clear as
        // what is left of it.
        let lifted = self.drop_look.body_of(id, widgets::now(), widgets::moves()) * (1.0 - self.fades.of(id, widgets::now()).content);
        // The room round a terminal's text is `terminal.padding_x` at the sides and `padding_y` at the bottom; a Thread keeps the 12 and 10 that it always had.
        let (side, foot) = if shows_chat { THREAD_ROOM } else { (self.config.terminal.room_x(), self.config.terminal.room_y()) };
        let body = probe::named(div(), move || format!("pane-body-{id}"))
            .flex_1()
            .min_h_0()
            .relative()
            .px(px(side))
            .pb(px(foot))
            // A card that gave its head's room back (`top_room.rs`) has no room above its text: the text keeps the same distance from the card's top as from its foot.
            .when(released, |this| this.pt(px(foot)))
            // A press on the room round the screen or the Thread, which no view of the pane covers, gives the pane the keyboard (`press_on_body`).
            .on_mouse_down(MouseButton::Left, cx.listener(move |this, _: &MouseDownEvent, window, cx| this.press_on_body(id, window, cx)))
            .when(lifted < 1.0, |this| this.opacity(lifted))
            // The last picture of the Thread that was left, under the screen that is coming and the card (`switch_picture`).
            .children(layer.under)
            .when(!shows_chat, |this| {
                let live = layer.live.wrap(id, pane.view.clone());
                // A pane that stands back keeps its live screen laid out and answering to keys, and does not draw it: the picture of the earlier time has only the pane's own colour under it (`replay_layer`).
                this.child(if stands_back { div().size_full().opacity(0.0).child(live).into_any_element() } else { live })
            })
            // The document of a program that speaks the Tern Surface Protocol, over its screen while it has one open.
            .when(!shows_chat && pane.tsp.read(cx).shows(cx), |this| this.child(pane.tsp.clone()))
            .when_some(pane.chat.clone().filter(|_| shows_chat), |this, chat| this.child(layer.live.wrap(id, chat)))
            // The screen of an earlier time over the live one, while the bar under the pane stands back (`replay_bar.rs`).
            .children(self.replay_layer(id, cx).into_iter().filter(|_| !shows_chat))
            // Outside the terminal's own view, so that its keys (paste,
            // select all) are not the find field's.
            .children(pane.view.read(cx).find.clone().filter(|_| !shows_chat))
            .children(self.render_pane_hud_overlays(id, rect, focused, shows_chat, dead, cx))
            // A Terminal pane whose person typed an agent's name offers the agent's Thread in one quiet line, over the foot of the text (`thread_offer`).
            .children(self.thread_offer(id, rect.w, side, foot, cx))
            // The words of a talk that began on this screen and could not be typed on it, over the foot of the text, above that offer where both are there (`screen_words`).
            .children(self.screen_words_line(id, rect.w, side, foot, cx))
            .when_some(banner, |this, (veil, banner)| this.child(veil).child(banner))
            // The sheet of omp's settings, while it is open over omp's own screen (`omp_door`): over the body, under the switch's card.
            .children(pane.omp_sheet.as_ref().filter(|_| !shows_chat).map(|door| door.element()))
            // The card of a pane that is being switched, over everything that the body has (`switch_cover`).
            .children(layer.card)
            .into_any_element();
        let mut parts = vec![body];
        parts.extend(self.ended_card(id, cx).filter(|_| !shows_chat && !linked));
        parts.extend(pane.view.read(cx).prompt_bar.clone().filter(|_| !shows_chat).map(|bar| bar.into_any_element()));
        parts.extend(self.replay_bar(id, rect, cx).filter(|_| !shows_chat));
        parts
    }

    /// The state of the link to this window's computer as a person is told it, by the banner and by the head of every pane alike: what the session says, held as `link_shown` says.
    fn link_as_shown(&self, cx: &gpui_kit::App) -> crate::session::Condition {
        let held = self.machine.as_deref().and_then(|machine| self.machines.read(cx).retry_shown(machine));
        link_shown(self.session.condition(), held)
    }

    /// The veil and the banner over a pane of a computer that the window lost the connection to: never a screen that
    /// is simply frozen. The veil lets the pointer through (what is on the screen can still be read, and copied).
    fn link_banner(&self, id: PaneId, cx: &mut Context<Self>) -> Option<(gpui_kit::Div, gpui_kit::Div)> {
        let theme = self.theme;
        let machine = self.machine.as_deref()?;
        let Some((headline, rest, button)) = link_words(machine, &self.link_as_shown(cx)) else {
            // The button of a computer that is back is not where it was.
            probe::forget_named(&format!("pane-reconnect-{id}"));
            probe::forget_exact("machine-wake");
            probe::forget_exact("machine-wake-sent");
            probe::forget_named("machine-tailscale-");
            if self.panes.get(&id).and_then(|p| p.note.as_ref()).is_some_and(|n| n.id == u64::MAX) {
                cx.spawn(async move |this, cx| {
                    let _ = this.update(cx, |this, _| {
                        if let Some(pane) = this.panes.get_mut(&id)
                            && pane.note.as_ref().is_some_and(|n| n.id == u64::MAX)
                        {
                            pane.note = None;
                        }
                    });
                })
                .detach();
            }
            return None;
        };
        if let Some(cfg) = self.config.machines.iter().find(|m| m.name.trim() == machine) {
            let (tx, rx) = futures::channel::oneshot::channel();
            crate::tailscale::ask_once(machine, &cfg.host, move |note| {
                let _ = tx.send(note);
            });
            cx.spawn(async move |this, cx| {
                if let Ok(Some(_)) = rx.await {
                    let _ = this.update(cx, |_, cx| cx.notify());
                }
            })
            .detach();
        }
        let ts_note = crate::tailscale::note_for(machine);
        if ts_note.is_none() {
            probe::forget_named("machine-tailscale-");
        }
        let wake_info = crate::config::State::wake_for(machine);
        if wake_info.is_none() {
            probe::forget_exact("machine-wake");
        }
        let wake_sent = crate::wake::wake_sent(machine);
        if !wake_sent {
            probe::forget_exact("machine-wake-sent");
        }
        let banner_note = match (&ts_note, wake_sent) {
            (Some(ts), true) => Some(format!("{ts} \u{b7} {}", crate::wake::WAKE_SENT_MESSAGE)),
            (Some(ts), false) => Some(ts.clone()),
            (None, true) => Some(crate::wake::WAKE_SENT_MESSAGE.to_string()),
            (None, false) => None,
        };
        if self.panes.get(&id).and_then(|p| p.note.as_ref()).map(|n| n.text.as_str()) != banner_note.as_deref() {
            let next_note = banner_note.map(|text| PaneNote {
                id: u64::MAX,
                text,
                bad: false,
                lasts: std::time::Duration::from_secs(60),
                above_field: false,
                error: false,
                plain: false,
                hold: Default::default(),
            });
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |this, _| {
                    if let Some(pane) = this.panes.get_mut(&id) {
                        pane.note = next_note;
                    }
                });
            })
            .detach();
        }
        let stuck = link_is_stuck(&self.link_as_shown(cx));
        // The server there was made by another build: a new Cursio put there is the way out (it is used by the next connection).
        let build_differs = matches!(self.session.condition(), crate::session::Condition::Stuck { short, .. } if short == crate::remote::Needs::Build.short());
        let color = if stuck { theme.danger } else { theme.warn };
        let veil = sheet_look::rounded_by(div().absolute().top_0().left_0().size_full(), self.card_radii(id)).bg(theme.card.opacity(0.55));
        let banner = div()
            .absolute()
            .left(px(12.0))
            .right(px(12.0))
            .bottom(px(12.0))
            .px(px(12.0))
            .py(px(8.0))
            .flex()
            .items_center()
            .gap(px(10.0))
            .shaped(crate::design::Form::Card)
            .bg(theme.overlay)
            .border_1()
            .border_color(color.opacity(0.6))
            .child(glyph(assets::ALERT, crate::controls::ICON, color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(crate::theme::medium())
                            .text_color(theme.text)
                            .child(SharedString::from(headline)),
                    )
                    // Why it cannot be reached comes right under what happened, in the text colour; what that means for the panes (`rest`) comes after it.
                    .when_some(ts_note, |col, ts| {
                        let slug = probe::slug(&ts, || "tailscale".into());
                        col.child(probe::named(
                            div().text_size(px(12.0)).text_color(theme.text).child(SharedString::from(ts)),
                            move || format!("machine-tailscale-{slug}"),
                        ))
                    })
                    .when(wake_sent, |col| {
                        col.child(probe::named(
                            div()
                                .text_size(px(12.0))
                                .text_color(theme.text_dim)
                                .child(crate::wake::WAKE_SENT_MESSAGE),
                            || "machine-wake-sent".into(),
                        ))
                    })
                    .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(rest))),
            )
            .when_some(wake_info, |banner, info| {
                let machine_name = machine.to_string();
                banner.child(probe::named(
                    crate::machines::again_button(("pane-wake", id), tr!("Wake"), color, 22.0, theme)
                        .tooltip(widgets::tip(crate::wake::WAKE_TOOLTIP, None, None, theme))
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            let _ = crate::wake::wake(&info.mac, &info.broadcast);
                            crate::wake::mark_sent(&machine_name);
                            this.reconnect_now(cx);
                            cx.notify();
                        })),
                    || "machine-wake".into(),
                ))
            })
            .when(build_differs, |banner| {
                banner.child(probe::named(
                    crate::machines::again_button(("pane-update", id), tr_f!("Update Cursio on {machine}", machine = machine), color, 22.0, theme).on_click(cx.listener(
                        |this, _: &ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.computer_do(crate::settings_ui::Computing::Update, cx);
                        },
                    )),
                    move || format!("pane-update-{id}"),
                ))
            })
            .child(probe::named(
                crate::machines::again_button(("pane-reconnect", id), button, color, 22.0, theme).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.reconnect_now(cx);
                    },
                )),
                move || format!("pane-reconnect-{id}"),
            ));
        Some((veil, banner))
    }
}

/// What the banner takes the link to be: what the session says, except that a link that only a person can mend, for the moment that the chip of the computer says a new try is being made
/// (`Machines::retry_shown`, `held` is the number of the try it says), is said to be mended by that try, so that the chip and the banner do not tell a person two things. A link that is up
/// is never held: typing is sent from the moment it is, and the banner says it is not.
fn link_shown(link: crate::session::Condition, held: Option<u32>) -> crate::session::Condition {
    use crate::session::Condition;
    match (link, held) {
        (Condition::Stuck { .. }, Some(tries)) => Condition::Mending { tries },
        (link, _) => link,
    }
}

/// Whether the connection is one that needs a person (`Condition::Stuck`): its banner is drawn in the colour of what failed and not of what is being mended. Asked of the
/// condition itself and never of the words on the button, which are the window's own and are another text in another language.
fn link_is_stuck(link: &crate::session::Condition) -> bool {
    matches!(link, crate::session::Condition::Stuck { .. })
}

/// What the banner over the panes of a computer says when the connection to it dropped: the headline, the rest, and the
/// word on the button. Nothing when it is up. Typing is not sent meanwhile (a key said minutes late, to a screen that has
/// moved on, does harm), and this is where that is said.
fn link_words(machine: &str, link: &crate::session::Condition) -> Option<(String, String, &'static str)> {
    use crate::session::Condition;
    match link {
        Condition::Up => None,
        Condition::Mending { tries } => Some((
            tr_f!("Lost the connection to {machine}. Reconnecting (try {tries}).", machine = machine, tries = tries),
            // What is not lost, said only as far as it is true (`session::resume`): the window's connection dropping stops nothing there, and when
            // the server that the window knew is found again each pane asks for its screen anew; a server that is not the one it knew has no panes.
            tr!("Typing is paused. What runs there carries on if the server there is still up.")
                .to_string(),
            tr!("Reconnect now"),
        )),
        Condition::Stuck { short, said } => {
            // words-allow: A banner over the pane with the pane under it, not a place, and its words are the Computers' own: fix14_states_one_look kept `Cannot reconnect` on purpose
            Some((tr_f!("Cannot reconnect to {machine}: {short}.", machine = machine, short = short), said.clone(), tr!("Try again")))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::Condition;

    #[test]
    fn a_bot_header_keeps_the_subject_only_when_it_adds_to_the_name() {
        let bot = crate::chat_ui::Addressee { name: "Ada".into(), role: None, project: None, avatar: "" };
        assert_eq!(thread_subject(None, "Ada"), Some("Ada"));
        assert_eq!(thread_subject(Some(&bot), "Ada"), None);
        assert_eq!(thread_subject(Some(&bot), " "), None);
        assert_eq!(thread_subject(Some(&bot), "Release"), Some("Release"));
    }

    #[test]
    fn a_connection_that_is_up_says_nothing_and_one_that_dropped_says_what_it_does() {
        assert_eq!(link_words("devbox", &Condition::Up), None);
        let (headline, rest, button) = link_words("devbox", &Condition::Mending { tries: 3 }).unwrap();
        assert_eq!(headline, "Lost the connection to devbox. Reconnecting (try 3).");
        assert!(rest.starts_with("Typing is paused"), "{rest}");
        assert_eq!(button, "Reconnect now");
    }

    #[test]
    fn a_link_that_needs_a_person_is_shown_as_being_mended_while_the_chip_says_a_try_is_made_and_a_link_that_is_up_never_is_held() {
        let stuck = Condition::Stuck { short: "needs a login", said: "No key.".into() };
        assert_eq!(link_shown(stuck.clone(), None), stuck, "no try was pressed: the banner says what the session says");
        assert_eq!(link_shown(stuck, Some(1)), Condition::Mending { tries: 1 }, "a try was pressed a moment ago: the banner says what the chip says");
        assert_eq!(link_shown(Condition::Up, Some(1)), Condition::Up, "typing is sent from the moment the link is up, whatever the chip is still saying");
        assert_eq!(link_shown(Condition::Mending { tries: 4 }, Some(1)), Condition::Mending { tries: 4 }, "a link that is being mended says its own number");
        let (headline, _, button) = link_words("devbox", &link_shown(Condition::Stuck { short: "needs a login", said: String::new() }, Some(1))).unwrap();
        assert_eq!((headline.as_str(), button), ("Lost the connection to devbox. Reconnecting (try 1).", "Reconnect now"));
    }

    #[test]
    fn what_needs_a_person_says_what_and_offers_another_try() {
        let stuck = Condition::Stuck { short: "host key changed", said: "Find out first.".into() };
        let (headline, rest, button) = link_words("devbox", &stuck).unwrap();
        assert_eq!(headline, "Cannot reconnect to devbox: host key changed.");
        assert_eq!(rest, "Find out first.");
        assert_eq!(button, "Try again");
    }

    #[test]
    fn a_connection_that_needs_a_person_is_known_by_its_condition_in_any_language() {
        let stuck = Condition::Stuck { short: "host key changed", said: "Find out first.".into() };
        let mending = Condition::Mending { tries: 2 };
        for speaking in [crate::i18n::Lang::En, crate::i18n::Lang::Ru] {
            let _speaking = crate::testkit::i18n::forced::speak(speaking);
            assert!(link_is_stuck(&stuck), "{speaking:?}: the banner of a connection that needs a person is the red one");
            assert!(!link_is_stuck(&mending), "{speaking:?}: one that is being mended is not");
            assert!(!link_is_stuck(&Condition::Up));
        }
        // The words on the button are not what tells: in Russian they are not the English of the code.
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        let (_, _, button) = link_words("devbox", &stuck).unwrap();
        assert_ne!(button, "Try again");
    }

    /// The head of an agent in a repository, as the study draws it: `omp` in `~/projects/alpha`, on `main`, with a sentence to say and the
    /// switch between the thread and the screen; the pane is alone in its tab (no zoom button).
    fn an_agent_head() -> HeaderChips {
        HeaderChips { heading_chars: 3, form: true, folder_chars: 16, branch_chars: 4, sentence_chars: 40, ..Default::default() }
    }

    #[test]
    fn the_head_of_an_agent_is_whole_at_860_loses_its_sentence_at_520_and_keeps_the_folder_and_the_switch_at_360() {
        let head = an_agent_head();
        // 860: everything.
        let wide = header_fit(860.0, head);
        assert_eq!(
            (wide.sentence, wide.branch, wide.folder, wide.form, wide.buttons),
            (ChipFit::Full, ChipFit::Full, ChipFit::Full, ChipFit::Full, Buttons::Full)
        );
        // 520: the sentence is gone (it needs about 160 points), the rest stays: folder and branch, and the switch.
        let middle = header_fit(520.0, head);
        assert_eq!(middle.sentence, ChipFit::Hidden);
        assert_eq!(
            (middle.branch, middle.folder, middle.form, middle.buttons),
            (ChipFit::Full, ChipFit::Full, ChipFit::Full, Buttons::Full)
        );
        // 360: the folder and the switch; the sentence and the branch are gone.
        let narrow = header_fit(360.0, head);
        assert_eq!((narrow.sentence, narrow.branch), (ChipFit::Hidden, ChipFit::Hidden));
        assert_eq!((narrow.folder, narrow.form), (ChipFit::Full, ChipFit::Full));
        assert!(narrow.heading_max >= 36.0, "the name keeps room: {}", narrow.heading_max);
        // At 330 the head still has room for the buttons that no one sees at rest (the switch is 24 points, not the 58 of two glyphs); they go
        // behind the `...` below about 322, before the folder goes.
        let roomy = header_fit(330.0, head);
        assert_eq!((roomy.folder, roomy.form, roomy.buttons), (ChipFit::Full, ChipFit::Full, Buttons::Full));
        let narrower = header_fit(300.0, head);
        assert_eq!((narrower.folder, narrower.form, narrower.buttons), (ChipFit::Full, ChipFit::Full, Buttons::Folded));
        // Narrower still, the folder goes, and then the switch: the `...` and the close button are what the head keeps the longest, and they
        // take 50 points (the folder goes at about 270 and the switch, which is 24 points and its gap, at 178).
        let narrowest = header_fit(200.0, head);
        assert_eq!((narrowest.folder, narrowest.form, narrowest.buttons), (ChipFit::Hidden, ChipFit::Full, Buttons::Folded));
        let least = header_fit(170.0, head);
        assert_eq!((least.folder, least.form, least.buttons), (ChipFit::Hidden, ChipFit::Hidden, Buttons::Folded));
    }

    #[test]
    fn a_head_that_narrows_gives_up_its_pieces_one_after_the_other_and_never_gets_them_back_nor_loses_the_name() {
        let rank = |fit: ChipFit| match fit {
            ChipFit::Hidden => 0,
            ChipFit::Icon => 1,
            ChipFit::Ellipsis => 2,
            ChipFit::Full => 3,
        };
        let crowded = HeaderChips {
            heading_chars: 10,
            zoomed: true,
            form: true,
            state_chars: Some(9),
            running: true,
            silence: Some(true),
            suggestion: true,
            zoomable: true,
            folder_chars: 16,
            branch_chars: 4,
            sentence_chars: 40,
            manager: false,
            door: false,
            find: false,
            asleep: false,
            parent_chars: 0,
            to_tab: false,
            // The chip that a plugin puts next to the title (b2701) is the first piece to give way and has its own table (`plugin_places_tests`): none here.
            place_chars: None,
            roster_chars: None,
            sound: false,
            hidden: PaneHide::default(),
            rename: false,
            reset: false,
        };
        // The widest at which a piece is no longer whole, or None when it stays whole to the narrowest head.
        let mut gone: std::collections::BTreeMap<&str, f32> = std::collections::BTreeMap::new();
        let mut prev = header_fit(1400.0, crowded);
        assert_eq!(
            (prev.sentence, prev.branch, prev.folder, prev.zoomed, prev.form, prev.state, prev.silence, prev.suggestion, prev.buttons, prev.running),
            (ChipFit::Full, ChipFit::Full, ChipFit::Full, ChipFit::Full, ChipFit::Full, ChipFit::Full, ChipFit::Full, ChipFit::Full, Buttons::Full, ChipFit::Full),
            "at 1400 everything is there"
        );
        for w in (120..1400).rev().step_by(2) {
            let cur = header_fit(w as f32, crowded);
            let mut note = |name: &'static str, was: u8, now: u8| {
                assert!(now <= was, "{name} came back at {w}");
                if now < was {
                    gone.entry(name).or_insert(w as f32);
                }
            };
            note("sentence", rank(prev.sentence), rank(cur.sentence));
            note("branch", rank(prev.branch), rank(cur.branch));
            note("silence", rank(prev.silence), rank(cur.silence));
            note("suggestion", rank(prev.suggestion), rank(cur.suggestion));
            note("zoomed", rank(prev.zoomed), rank(cur.zoomed));
            note("form", rank(prev.form), rank(cur.form));
            note("buttons", (prev.buttons == Buttons::Full) as u8, (cur.buttons == Buttons::Full) as u8);
            note("folder", rank(prev.folder), rank(cur.folder));
            note("running", rank(prev.running), rank(cur.running));
            note("state", rank(prev.state), rank(cur.state));
            assert!(cur.heading_max >= 36.0, "the name keeps room at {w}");
            prev = cur;
        }
        // The first to give way is the sentence, then the branch; then the buttons go behind the `...`, then the folder, then the word of
        // what runs, then the words of the state; and the switch, which is one icon, is the last of all.
        let at = |name: &str| gone[name];
        assert!(at("sentence") > at("branch"), "{gone:?}");
        assert!(at("branch") > at("silence"), "{gone:?}");
        assert!(at("silence") > at("suggestion") && at("suggestion") > at("zoomed"), "{gone:?}");
        assert!(at("zoomed") > at("buttons"), "{gone:?}");
        assert!(at("buttons") > at("folder"), "{gone:?}");
        assert!(at("folder") > at("running"), "{gone:?}");
        assert!(at("running") > at("state"), "{gone:?}");
        assert!(at("state") > at("form"), "{gone:?}");
        // At 120 points nothing but the switch (or its row behind the menu) is left to the head.
        assert_eq!((prev.sentence, prev.branch, prev.folder), (ChipFit::Hidden, ChipFit::Hidden, ChipFit::Hidden));
    }

    #[test]
    fn the_badge_of_a_manager_gives_its_word_and_then_itself_up_after_the_sentence_and_the_folder() {
        let rank = |fit: ChipFit| match fit {
            ChipFit::Hidden => 0,
            ChipFit::Icon => 1,
            ChipFit::Ellipsis => 2,
            ChipFit::Full => 3,
        };
        let head = HeaderChips { manager: true, ..an_agent_head() };
        let unmarked = HeaderChips { manager: false, ..head };
        assert_eq!(header_fit(1400.0, head).manager, ChipFit::Full, "the badge and its word at rest");
        assert_eq!(header_fit(1400.0, unmarked).manager, ChipFit::Hidden, "a pane that is no manager has none");
        let mut prev = header_fit(1400.0, head);
        // (the widest head at which the word was gone, and the widest at which the badge was)
        let (mut word_gone, mut badge_gone, mut sentence_gone, mut folder_gone) = (None, None, None, None);
        for w in (120..1400).rev().step_by(2) {
            let cur = header_fit(w as f32, head);
            assert!(rank(cur.manager) <= rank(prev.manager), "the badge came back at {w}");
            assert!(cur.heading_max >= 36.0, "the name keeps room at {w}");
            if cur.manager == ChipFit::Icon && word_gone.is_none() {
                word_gone = Some(w);
            }
            if cur.manager == ChipFit::Hidden && badge_gone.is_none() {
                badge_gone = Some(w);
            }
            if cur.sentence == ChipFit::Hidden && sentence_gone.is_none() {
                sentence_gone = Some(w);
            }
            if cur.folder == ChipFit::Hidden && folder_gone.is_none() {
                folder_gone = Some(w);
            }
            prev = cur;
        }
        let (word_gone, badge_gone) = (word_gone.expect("the word goes"), badge_gone.expect("the badge goes"));
        assert!(sentence_gone.unwrap() > word_gone, "what the agent said goes before the word of the badge");
        assert!(folder_gone.unwrap() > word_gone, "the folder goes before the badge: the crown outlasts it");
        assert!(word_gone > badge_gone, "the word goes before the crown");
        // Narrower than any of that it is the pane's menu that says it is one (`manager_lines`), and the name was never given up.
        assert_eq!(prev.manager, ChipFit::Hidden);
    }

    #[test]
    fn the_crown_of_a_manager_outlasts_the_word_of_what_runs() {
        // A head of 252 points (a pane of 280) held the crown alone before the word of what runs came, and the word is wider than the
        // crown: given up after it, it took the crown with it. Before the crown, the head is as it was without the word.
        let head = HeaderChips { manager: true, running: true, ..an_agent_head() };
        let without = HeaderChips { running: false, ..head };
        let fit = header_fit(252.0, head);
        assert_eq!((fit.manager, fit.running), (ChipFit::Icon, ChipFit::Hidden), "{fit:?}");
        assert_eq!(header_fit(252.0, without).manager, ChipFit::Icon, "the same crown as the head that has no word");
        // Wide enough for both, both are there; narrower than the crown, neither.
        let wide = header_fit(860.0, head);
        assert_eq!((wide.manager, wide.running), (ChipFit::Full, ChipFit::Full));
        let none = header_fit(120.0, head);
        assert_eq!((none.manager, none.running), (ChipFit::Hidden, ChipFit::Hidden));
    }

    #[test]
    fn the_head_of_a_pane_with_a_crowd_of_chips_keeps_its_buttons_inside_and_its_name_cut_to_what_is_left() {
        let crowded = HeaderChips {
            heading_chars: 10,
            zoomed: true,
            form: true,
            state_chars: Some(18),
            running: true,
            silence: Some(true),
            suggestion: true,
            zoomable: true,
            ..Default::default()
        };
        let wide = header_fit(1200.0, crowded);
        assert_eq!(wide.zoomed, ChipFit::Full);
        assert_eq!(wide.form, ChipFit::Full);
        assert_eq!(wide.state, ChipFit::Full);
        assert_eq!(wide.running, ChipFit::Full);
        assert_eq!(wide.silence, ChipFit::Full);
        assert_eq!(wide.suggestion, ChipFit::Full);
        assert_eq!(wide.buttons, Buttons::Full);

        // At 140% scale, a 440..560 pt pane is 314..400 design pt wide.
        let narrow_140 = header_fit(314.0, crowded);
        assert_eq!(narrow_140.silence, ChipFit::Hidden);
        assert_eq!(narrow_140.suggestion, ChipFit::Hidden);
        // The word of what runs and the words of the chip have no room beside the switch: the pane's menu and the tile's tooltip say them.
        assert_eq!((narrow_140.running, narrow_140.state), (ChipFit::Hidden, ChipFit::Hidden));
        // The switch stays and the buttons are behind the `...`, while `heading_max` is capped so that the buttons never overflow the pane.
        assert_eq!((narrow_140.form, narrow_140.buttons), (ChipFit::Full, Buttons::Folded));
        assert!(narrow_140.heading_max >= 36.0 && narrow_140.heading_max <= 180.0);
    }

    #[test]
    fn the_state_chip_has_words_only_for_what_needs_them_and_a_pane_at_rest_or_at_work_has_none() {
        // Nothing to say: no chip at all. How a pane that works or is done stands is the dot of its tile.
        assert_eq!(state_chip(None, "", false), None);
        assert_eq!(state_chip(Some("working"), "Reading lib.rs", false), None);
        assert_eq!(state_chip(Some("done"), "Done", false), None);
        // What needs the person is said in words, and so is a failure.
        assert_eq!(
            state_chip(Some("waiting"), "Needs you", false),
            Some(StateChip { stand: Some(Stand::Needs), text: Some("Needs you".into()) })
        );
        assert_eq!(state_chip(Some("failed"), "Failed", false).unwrap().text.as_deref(), Some("Failed"));
        // A pane that ended has no chip: its tile has the red dot, and its line says how.
        assert_eq!(state_chip(None, "", true), None);
        assert_eq!(state_chip(Some("waiting"), "Needs you", true), None);
    }

    #[test]
    fn the_word_of_what_runs_outlasts_the_folder_and_goes_before_the_words_of_a_pane_that_needs_a_person() {
        // MENDED to the new fact (build157, item 2): the word is `12 processes`, 12 points wider than `12 running` (`RUNNING_WORD` 84, it was 72),
        // so the head keeps what it kept at 360 from 372.
        // A short name, a folder, and something that runs: at 372 the head keeps both, with the switch.
        let short = HeaderChips { heading_chars: 3, form: true, folder_chars: 16, running: true, ..Default::default() };
        let fit = header_fit(372.0, short);
        assert_eq!((fit.running, fit.folder, fit.form), (ChipFit::Full, ChipFit::Full, ChipFit::Full));
        // A longer name takes room, and the folder is what goes: what runs is kept.
        let long = HeaderChips { heading_chars: 12, ..short };
        let fit = header_fit(372.0, long);
        assert_eq!((fit.running, fit.folder, fit.form), (ChipFit::Full, ChipFit::Hidden, ChipFit::Full));
        // A pane with nothing running has no word, and its head is the head it was.
        let none = HeaderChips { running: false, ..long };
        assert_eq!(header_fit(372.0, none).running, ChipFit::Hidden);
        assert_eq!(header_fit(372.0, none).folder, ChipFit::Full, "without the word the folder has its room, as it had");
        // The word goes before the words of the chip that says a pane needs the person.
        let asks = HeaderChips { state_chars: Some(9), ..long };
        let gone = |pick: fn(&HeaderFit) -> ChipFit| (100..1000).rev().find(|width| pick(&header_fit(*width as f32, asks)) == ChipFit::Hidden).unwrap();
        assert!(gone(|fit| fit.running) > gone(|fit| fit.state), "the word is given up before the chip's words");
    }

    #[test]
    fn what_became_of_a_pane_is_all_its_line_says_and_a_pane_that_is_well_says_where_it_is() {
        // Mended to the new call (`ended_words` is also told the Computer the pane is on, and a wait for a person is told by its reason, not by a yes): these are the panes of this Mac, which have
        // no Computer, and their lines are as they were.
        assert_eq!(ended_words(None, false, false, None, None), None);
        assert_eq!(ended_words(Some(1), false, false, None, None).as_deref(), Some("exited with code 1"));
        assert_eq!(ended_words(Some(0), true, false, None, None).as_deref(), Some("Cursio's background server went away"), "a lost pane is lost, whatever its code");
        assert_eq!(ended_words(None, false, true, None, None).as_deref(), Some("reconnecting to Cursio's background server\u{2026}"));
        assert_eq!(ended_words(None, false, true, Some("needs a login"), None).as_deref(), Some("cannot reach Cursio's background server"));
        let well = quiet_words(None, Some("~/projects/alpha".into()), Some("main".into()), Some("Done".into()));
        assert_eq!((well.place.as_deref(), well.branch.as_deref(), well.sentence.as_deref()), (Some("~/projects/alpha"), Some("main"), Some("Done")));
        let ended = quiet_words(ended_words(Some(1), false, false, None, None), Some("~/projects/alpha".into()), Some("main".into()), Some("Done".into()));
        assert_eq!((ended.place.as_deref(), ended.branch, ended.sentence), (Some("exited with code 1"), None, None));
    }

    #[test]
    fn a_program_that_windows_ended_is_said_with_its_status_in_words_and_one_that_chose_its_code_with_the_number() {
        // The words of every other line of a program's end (`acp::exit_words`): the status of Windows in hex and with its name, and any other code as the number it is.
        for (code, windows) in [(0xC000_0005_u32 as i32, "0xC0000005, access violation"), (0xC000_0135_u32 as i32, "0xC0000135, a library it needs was not found"), (0xC000_0374_u32 as i32, "0xC0000374")] {
            let said = ended_words(Some(code), false, false, None, None).unwrap();
            assert_eq!(said, format!("exited with code {}", if cfg!(windows) { windows.to_string() } else { code.to_string() }));
        }
        for code in [1, 2, 127, 130, -1] {
            assert_eq!(ended_words(Some(code), false, false, None, None), Some(format!("exited with code {code}")));
        }
    }

    #[test]
    fn a_pane_of_a_computer_says_the_computer_where_it_is_reached_again_and_why_it_cannot_be_reached() {
        // Mended to the new fact: a wait for the person is told by its reason (`waits`), and the line says the reason after the Computer's name instead of "cannot be reached" for every cause.
        let of_this_mac = |waits| ended_words(None, false, true, waits, None).unwrap();
        for waits in [None, Some("needs a login")] {
            let said = ended_words(None, false, true, waits, Some("devbox")).unwrap();
            assert!(said.contains("devbox"), "the line names the Computer, as the banner does: {said}");
            assert_ne!(said, of_this_mac(waits), "and not the server that a person has never heard of");
        }
        // A try that is made and a wait for the person stay two lines, and the wait says why.
        let waiting = ended_words(None, false, true, Some("needs a login"), Some("devbox")).unwrap();
        assert_ne!(ended_words(None, false, true, None, Some("devbox")).as_deref(), Some(waiting.as_str()));
        assert!(waiting.contains("needs a login"), "the reason is what the person acts on: {waiting}");
        // A wait that has no reason to give is still a Computer out of reach.
        let unsaid = ended_words(None, false, true, Some(""), Some("devbox")).unwrap();
        assert!(unsaid.contains("devbox") && unsaid != waiting, "{unsaid}");
        // What is not about reaching the Computer is said as it was, wherever the pane is.
        assert_eq!(ended_words(None, false, false, None, Some("devbox")), None);
        assert_eq!(ended_words(Some(1), false, false, None, Some("devbox")), ended_words(Some(1), false, false, None, None));
        assert_eq!(ended_words(Some(0), true, true, None, Some("devbox")), ended_words(Some(0), true, true, None, None), "a lost pane is lost");
    }

    #[test]
    fn a_link_that_waits_says_why_as_the_list_does_and_a_link_that_mends_itself_says_nothing() {
        use crate::session::Condition;
        assert_eq!(link_wait(&Condition::Up), None);
        assert_eq!(link_wait(&Condition::Mending { tries: 2 }), None, "a try that is being made is not a wait for a person");
        for short in ["needs a login", "no Cursio there", "host key changed"] {
            let (words, ink) = link_wait(&Condition::Stuck { short, said: String::new() }).expect("a stuck link has a reason");
            let listed = super::sidebar::says::says(true, crate::machines::Status::Stuck(short), false, None).expect("the list says it too");
            assert_eq!(ink, listed.ink, "the head is as loud as the list is: {short}");
            assert_eq!(words.to_lowercase(), listed.words.to_lowercase(), "the head says the words of the list: {short}");
            assert!(words.chars().next().is_some_and(char::is_lowercase), "after the Computer's name the reason runs on: {words}");
        }
    }

    #[test]
    fn what_became_of_a_pane_is_as_loud_as_the_list_says_the_same_state_and_a_pane_that_is_well_is_quiet() {
        assert_eq!(ended_ink(None, true, false, None), Some(Ink::Danger), "a server that went away");
        assert_eq!(ended_ink(Some(0), true, false, None), Some(Ink::Danger), "a lost pane is lost, whatever its code");
        assert_eq!(ended_ink(Some(2), false, false, None), Some(Ink::Danger), "a program that failed");
        assert_eq!(ended_ink(None, false, true, None), Some(Ink::Warn), "a link that is picked up again by itself");
        assert_eq!(ended_ink(None, false, true, Some(Ink::Danger)), Some(Ink::Danger), "a login is the person's to settle");
        assert_eq!(ended_ink(None, false, true, Some(Ink::Warn)), Some(Ink::Warn), "a thing to put there is a warning, as in the list");
        assert_eq!(ended_ink(Some(0), false, false, None), None, "a program that ended well says it in the quiet ink");
        assert_eq!(ended_ink(None, false, false, None), None);
    }

    #[test]
    fn the_line_of_the_head_says_of_the_folder_only_what_the_name_does_not() {
        let place = |name: &str, folder: Option<&str>| place_beside(name, folder.map(String::from));
        assert_eq!(place("~", Some("~")), None, "a shell called by its folder says it once");
        // Mended to the new fact: `alpha` in `~/projects/alpha` said its own name twice, once as the name and once at the end of the path. The line keeps the part that the name leaves out.
        assert_eq!(place("alpha", Some("~/projects/alpha")).as_deref(), Some("~/projects"), "where the folder stands, not its name again");
        assert_eq!(place("alpha", Some("~/alpha")).as_deref(), Some("~"));
        assert_eq!(place("alpha", Some("C:\\work\\alpha")).as_deref(), Some("C:\\work"), "a path of Windows is cut at its own separator");
        assert_eq!(place("tmp", Some("/tmp")), None, "a folder in the root has no parent worth saying");
        assert_eq!(place("alpha", Some("/alpha")), None);
        assert_eq!(place("alpha", Some("~/projects/myalpha")).as_deref(), Some("~/projects/myalpha"), "a folder that only ends with the same letters is another folder");
        assert_eq!(place("alpha", Some("~/projects/alpha + docs")).as_deref(), Some("~/projects/alpha + docs"), "the folders that were added stay with it");
        assert_eq!(place("Claude", Some("~/projects/alpha")).as_deref(), Some("~/projects/alpha"));
        assert_eq!(place("", Some("~/projects/alpha")).as_deref(), Some("~/projects/alpha"), "no name to leave out");
        assert_eq!(place("~", None), None);
    }

    #[test]
    fn the_line_of_the_head_calls_the_folder_of_an_assistants_own_what_it_is_and_not_its_path_or_the_name_it_was_made_with() {
        let place = |name: &str, folder: &str| place_beside(name, Some(folder.to_string()));
        let words = tr!("Its own folder");
        let home = "~/.cursio/assistant-homes/asst-0123456789abcdef0123456789abcdef/Mira";
        // Whatever the Thread is called (the assistant under the name it was made with or the one it was renamed to, the agent, nothing), the line says the same: not the id that stands in the path,
        // and not the leaf, which is the name the assistant had when its folder was made.
        for name in ["Mira", "Robin", "Claude", ""] {
            assert_eq!(place(name, home).as_deref(), Some(words), "{name:?}");
        }
        // The folders that were added to the Thread stay after it, as they do after any folder.
        assert_eq!(place("Robin", &format!("{home} + docs, tools")), Some(format!("{words} + docs, tools")));
        // Any other folder is as it was: one of the same leaf, one inside it, and one that stands under a folder of the same name with no folder of an id between.
        assert_eq!(place("Mira", "~/projects/Mira").as_deref(), Some("~/projects"));
        assert_eq!(place("Robin", &format!("{home}/src")).as_deref(), Some(format!("{home}/src").as_str()));
        assert_eq!(place("Robin", "~/.cursio/assistant-homes/Mira").as_deref(), Some("~/.cursio/assistant-homes/Mira"));
        // Where the Thread has no folder to say there is nothing to say.
        assert_eq!(place_beside("Mira", None), None);
    }

    #[test]
    fn the_grey_line_of_the_head_says_what_the_agent_said_in_plain_words_and_nothing_when_it_said_no_words() {
        let line = |message: &str| head_sentence(message);
        // A heading, a list and some emphasis are read as the words they are, not as the marks they were written with.
        assert_eq!(line("# Heading one").as_deref(), Some("Heading one"));
        assert_eq!(line("## Part 1").as_deref(), Some("Part 1"));
        assert_eq!(line("- **Fixed** the `parse` step").as_deref(), Some("Fixed the parse step"));
        // A `#` that belongs to the sentence stays, and a stop is the one word it is everywhere.
        assert_eq!(line("Closed issue #42 for good").as_deref(), Some("Closed issue #42 for good"));
        assert_eq!(line("Cancelled").as_deref(), Some("Stopped"));
        // What began with a fence, or with nothing, has no words to show.
        assert_eq!(line("```rust"), None);
        assert_eq!(line("  "), None);
    }

    fn told_log(events: Vec<crate::chat::Event>) -> crate::chat::ChatLog {
        let mut log = crate::chat::ChatLog::default();
        for event in events {
            log.apply(event);
        }
        log
    }

    #[test]
    fn a_chat_that_ended_badly_has_its_word_in_the_chip_and_no_line_and_a_stop_is_stopped() {
        use crate::chat::{Event, How};
        let user = |text: &str, queued: bool| Event::User { text: text.into(), queued, files: Vec::new() };
        let done = |how| Event::Done { how, words: "cancelled".into(), secs: 1 };
        let said = Event::Said { text: "Looking.".into(), fresh: true };
        // The turn that the last row ends, when it did not end well: a stop and a failure, and not a turn that went well or that goes on.
        let stopped = told_log(vec![user("go", false), Event::Started, said.clone(), done(How::Stopped)]);
        assert_eq!(ended_badly(&stopped), Some(How::Stopped));
        let failed = told_log(vec![user("go", false), Event::Started, done(How::Failed)]);
        assert_eq!(ended_badly(&failed), Some(How::Failed));
        // The checkpoint of the turn is a row that follows the footer: it is not what the turn ended with.
        let checkpoint = Event::Checkpoint { turn: 1, scope: String::new(), root: String::new(), files: 0 };
        let failed_with_one = told_log(vec![user("go", false), Event::Started, done(How::Failed), checkpoint.clone()]);
        assert_eq!(ended_badly(&failed_with_one), Some(How::Failed));
        let stopped_with_one = told_log(vec![user("go", false), Event::Started, said.clone(), done(How::Stopped), checkpoint.clone()]);
        assert_eq!(ended_badly(&stopped_with_one), Some(How::Stopped));
        let fine_with_one = told_log(vec![user("go", false), Event::Started, said.clone(), done(How::Fine), checkpoint]);
        assert_eq!(ended_badly(&fine_with_one), None);
        let fine = told_log(vec![user("go", false), Event::Started, said.clone(), done(How::Fine)]);
        assert_eq!(ended_badly(&fine), None);
        let going = told_log(vec![user("go", false), Event::Started, said.clone()]);
        assert_eq!(ended_badly(&going), None);
        assert_eq!(ended_badly(&crate::chat::ChatLog::default()), None, "nothing was said");
        // What waits for its turn has begun none; a message that was said since is another turn, which is not over.
        let waiting = told_log(vec![user("go", false), Event::Started, done(How::Stopped), user("later", true)]);
        assert_eq!(ended_badly(&waiting), Some(How::Stopped));
        let again = told_log(vec![user("go", false), Event::Started, done(How::Stopped), user("again", false), Event::Started]);
        assert_eq!(ended_badly(&again), None);
        // The word and the line of the header, for each way the agent stands and the turn ended.
        assert_eq!(ended_says(Some("done"), Some(How::Stopped), false), (Some("stopped"), false), "the agent is done, it was stopped, and the line that says so is out of sight");
        assert_eq!(
            ended_says(Some("done"), Some(How::Stopped), true),
            (Some("done"), false),
            "the line that says Stopped is in sight: the head neither has the chip nor says it in the agent's words"
        );
        for in_sight in [false, true] {
            assert_eq!(ended_says(Some("failed"), Some(How::Failed), in_sight), (Some("failed"), false));
            assert_eq!(ended_says(Some("failed"), None, in_sight), (Some("failed"), true), "a failure that the feed has no turn for keeps the line that tells it");
            assert_eq!(ended_says(Some("done"), None, in_sight), (Some("done"), true));
            assert_eq!(ended_says(Some("done"), Some(How::Fine), in_sight), (Some("done"), true));
            assert_eq!(ended_says(Some("working"), Some(How::Stopped), in_sight), (Some("working"), true));
            assert_eq!(ended_says(Some("waiting"), Some(How::Failed), in_sight), (Some("waiting"), true));
            assert_eq!(ended_says(None, Some(How::Stopped), in_sight), (None, true));
        }
        // The chip that follows from it: a stop whose line is in sight has none, and one whose line is out of sight has the word.
        let chip_of = |in_sight: bool| {
            let (word, _) = ended_says(Some("done"), Some(How::Stopped), in_sight);
            state_chip(word, "Done", false).and_then(|chip| chip.text)
        };
        assert_eq!((chip_of(true), chip_of(false)), (None, Some("Stopped".to_string())));
        // The chip: the one word, as quiet as a pane that is done for a stop, and in the colour of a failure for one. A pane that is done has none.
        assert_eq!(state_of_word("stopped"), AgentState::Done);
        assert_eq!(state_chip(Some("stopped"), "Done", false), Some(StateChip { stand: Some(Stand::Stopped), text: Some("Stopped".into()) }));
        assert_eq!(state_chip(Some("failed"), "Failed", false), Some(StateChip { stand: Some(Stand::Failed), text: Some("Failed".into()) }));
        assert_eq!(state_chip(Some("done"), "Done", false), None);
        assert_eq!(state_chip(Some("stopped"), "Done", true), None, "a pane that ended says how it ended on its line");
        // The words of the chip and of the engine's stop are one: a stop is not `Cancelled` anywhere that a person reads.
        assert_eq!(crate::activity::said_words("Cancelled"), "Stopped");
    }

    #[test]
    fn the_tooltip_of_the_tile_says_what_the_head_had_no_room_for_in_order() {
        assert_eq!(state_words(None, None, None, 0, None, None), "");
        assert_eq!(state_words(Some("working"), None, Some("main"), 0, None, None), "working \u{b7} main");
        assert_eq!(
            state_words(Some("working"), Some("~/projects/alpha"), Some("main"), 2, Some("node \u{b7} 340 MB"), Some("Reading lib.rs")),
            "working \u{b7} ~/projects/alpha \u{b7} main \u{b7} 2 subagents \u{b7} node \u{b7} 340 MB \u{b7} Reading lib.rs"
        );
        assert_eq!(state_words(None, None, None, 1, None, None), "1 subagent");
    }

    #[test]
    fn the_words_that_say_a_pane_needs_a_person_stay_after_the_buttons_have_gone_behind_the_menu_and_the_switch_outlasts_them() {
        let at_rest = HeaderChips { heading_chars: 12, form: true, state_chars: Some(9), zoomable: true, ..Default::default() };
        // At the width of two panes side by side in a window of nine hundred points the head has all of it.
        let two_panes = header_fit(460.0, at_rest);
        assert_eq!((two_panes.state, two_panes.form, two_panes.buttons), (ChipFit::Full, ChipFit::Full, Buttons::Full));
        // A little narrower, the buttons are behind the `...` and the chip still has its words.
        let narrower = header_fit(380.0, at_rest);
        assert_eq!((narrower.state, narrower.form, narrower.buttons), (ChipFit::Full, ChipFit::Full, Buttons::Folded));
        // Narrower still, the words go (the tile says it by its dot and its tooltip) and the switch stays.
        let narrowest = header_fit(300.0, at_rest);
        assert_eq!((narrowest.state, narrowest.form), (ChipFit::Hidden, ChipFit::Full));
    }

    #[test]
    fn the_switch_is_one_button_of_the_heads_own_size_and_the_last_thing_the_head_folds_into_the_menu() {
        // The head's own button: 24 points, and no piece of its own for words that are not there.
        assert_eq!(FORM_BUTTON, controls::ICON_BUTTON);
        assert_eq!(GIVEN_UP.last(), Some(&Piece::Form), "the last of all");
        assert_eq!(GIVEN_UP.iter().filter(|piece| **piece == Piece::Form).count(), 1);
        for head in [a_crowded_head(), an_agent_head(), HeaderChips { heading_chars: 12, form: true, state_chars: Some(9), zoomable: true, ..Default::default() }] {
            let mut hidden_at = None;
            for width in ((crate::layout::MIN_PANE as usize)..1700).rev() {
                let fit = header_fit(width as f32, head);
                // A button is drawn or it is behind the menu: never a half, never a word beside it.
                assert!(matches!(fit.form, ChipFit::Full | ChipFit::Hidden), "{fit:?} at {width}");
                if fit.form == ChipFit::Hidden {
                    hidden_at.get_or_insert(width);
                    // It goes after everything else the head could have given up: the rest of the head is already behind the menu.
                    assert_eq!((fit.sentence, fit.branch, fit.folder, fit.state), (ChipFit::Hidden, ChipFit::Hidden, ChipFit::Hidden, ChipFit::Hidden), "{fit:?} at {width}");
                    assert_eq!((fit.silence, fit.suggestion, fit.zoomed, fit.manager, fit.buttons), (ChipFit::Hidden, ChipFit::Hidden, ChipFit::Hidden, ChipFit::Hidden, Buttons::Folded), "{fit:?} at {width}");
                } else {
                    assert!(hidden_at.is_none(), "the switch came back at {width}");
                }
            }
            // A head of 480 points, the width of two panes in a window of a thousand, has it, and so has one of 300, whatever else it folded.
            assert_eq!(header_fit(480.0, head).form, ChipFit::Full, "{head:?}");
            assert_eq!(header_fit(300.0, head).form, ChipFit::Full, "{head:?}");
        }
        // The crowded head at 480 has folded most of what it has (the buttons are behind the `...`) and keeps the switch and the close button.
        let at_480 = header_fit(480.0, a_crowded_head());
        assert_eq!((at_480.form, at_480.buttons), (ChipFit::Full, Buttons::Folded), "{at_480:?}");
        assert_eq!((at_480.sentence, at_480.branch), (ChipFit::Hidden, ChipFit::Hidden), "{at_480:?}");
    }

    /// What a head cannot do without, whatever its width: the padding, the tile, the gaps before the name, the line and the buttons, and the
    /// two buttons that stay, the `...` and the close button. The name takes what is left of the pane after these.
    const LEAST: f32 = PAD + TILE + 3.0 * GAP + 24.0 + crate::design::rhythm::BETWEEN_BUTTONS + 24.0;

    #[test]
    fn the_least_head_that_the_panels_leave_the_first_card_is_the_one_these_widths_are_written_for() {
        // `head_least` is what the panels ask of a card whose head wears the window's corner (`one_row::corner_head_least`): the same sum as the least that is pinned here.
        assert_eq!(head_least(), LEAST);
    }

    #[test]
    fn a_head_that_has_folded_its_buttons_keeps_the_dots_and_the_close_button_and_cuts_the_name_to_leave_them_room() {
        // A tile and a name of three letters, nothing else: what the buttons take is all that is left to tell.
        let bare = HeaderChips { heading_chars: 3, ..Default::default() };
        // Mended to the new fact by `build133` t4 (rule 8): the buttons stand 4 apart (`design::rhythm::BETWEEN_BUTTONS`) and not 2, so the four of
        // this head take 108 and not 102, and it keeps them all from 204 (it was 198) and the name has 2 points less when they are folded.
        assert_eq!(header_fit(206.0, bare).buttons, Buttons::Full, "all the buttons while they fit");
        let folded = header_fit(190.0, bare);
        assert_eq!(folded.buttons, Buttons::Folded);
        // 190 - 22 of padding - 20 of tile - 3 gaps of 8 - 52 (the dots, 4, the close button) is what the name may take.
        assert_eq!(folded.heading_max, 72.0);
    }

    #[test]
    fn the_name_never_takes_the_room_of_the_dots_and_the_close_button_in_any_pane_the_layout_makes() {
        // The narrowest pane that the layout makes has the room that the least head needs, and some for the name.
        const { assert!(LEAST <= crate::layout::MIN_PANE) };
        let heads = [
            HeaderChips { heading_chars: 3, ..Default::default() },
            HeaderChips { heading_chars: 40, form: true, zoomable: true, folder_chars: 30, branch_chars: 12, sentence_chars: 80, ..Default::default() },
            an_agent_head(),
            HeaderChips {
                heading_chars: 10,
                zoomed: true,
                form: true,
                state_chars: Some(18),
                running: true,
                silence: Some(true),
                suggestion: true,
                zoomable: true,
                folder_chars: 16,
                branch_chars: 4,
                sentence_chars: 40,
                manager: true,
                door: false,
                find: false,
                asleep: false,
                parent_chars: 0,
                to_tab: false,
                // The chip that a plugin puts next to the title (b2701) is the first piece to give way and has its own table (`plugin_places_tests`): none here.
                place_chars: None,
                roster_chars: None,
                sound: false,
                hidden: PaneHide::default(),
                rename: false,
                reset: false,
            },
        ];
        for head in heads {
            for width in (crate::layout::MIN_PANE as usize)..1400 {
                let fit = header_fit(width as f32, head);
                assert!(
                    fit.heading_max <= (width as f32 - LEAST).max(36.0),
                    "at {width} the name may take {} and pushes the close button out ({head:?})",
                    fit.heading_max
                );
            }
        }
    }

    #[test]
    fn the_menu_of_a_folded_head_has_the_splits_and_not_the_close_button_that_stays_in_the_head() {
        let keys = |buttons| button_rows(buttons).into_iter().map(|(_, key, _, _)| key).collect::<Vec<_>>();
        assert_eq!(keys(Buttons::Folded), ["split-right", "split-down"]);
        assert!(keys(Buttons::Full).is_empty(), "a head that has all its buttons has no row for them");
    }

    #[test]
    fn copy_session_id_is_offered_only_for_a_pane_that_shows_a_chat_with_a_session() {
        let with_session = crate::chat::ChatLog { session: Some("sess-42".into()), ..Default::default() };
        assert_eq!(chat_session_id(true, Some(&with_session)).as_deref(), Some("sess-42"));
        assert_eq!(chat_session_id(false, Some(&with_session)), None, "terminal view does not offer it");

        let mut blank = crate::chat::ChatLog::default();
        assert_eq!(chat_session_id(true, Some(&blank)), None);
        blank.session = Some("   ".into());
        assert_eq!(chat_session_id(true, Some(&blank)), None);
        assert_eq!(chat_session_id(true, None), None);
    }

    /// The crowded head of the tests above, with the zoom button and every chip a head has.
    fn a_crowded_head() -> HeaderChips {
        HeaderChips {
            heading_chars: 10,
            zoomed: true,
            form: true,
            state_chars: Some(9),
            running: true,
            silence: Some(true),
            suggestion: true,
            zoomable: true,
            folder_chars: 16,
            branch_chars: 4,
            sentence_chars: 40,
            manager: true,
            door: false,
            find: false,
            asleep: false,
            parent_chars: 0,
            to_tab: false,
            // The chip that a plugin puts next to the title (b2701) is the first piece to give way and has its own table (`plugin_places_tests`): none here.
            place_chars: None,
            roster_chars: None,
            sound: false,
            hidden: PaneHide::default(),
            rename: false,
            reset: false,
        }
    }

    #[test]
    fn the_buttons_of_plugins_are_the_first_thing_the_head_gives_up_and_what_comes_after_goes_as_if_they_were_not_there() {
        let heads = [a_crowded_head(), an_agent_head(), HeaderChips { heading_chars: 12, form: true, state_chars: Some(9), zoomable: true, ..Default::default() }];
        for head in heads {
            for count in [1usize, 2, 4, 12] {
                let mut folded_at = None;
                for width in (100..1700).rev() {
                    let (with, without) = (header_fit_with(width as f32, head, count), header_fit(width as f32, head));
                    assert_eq!(without.plugins, ChipFit::Hidden, "a head that has none of them draws none");
                    if with.plugins == ChipFit::Hidden {
                        // The head that lost them is the head that never had them: every piece, and the room the name has.
                        assert_eq!(with, without, "{count} buttons, head folded at {width}");
                        folded_at.get_or_insert(width);
                        continue;
                    }
                    assert!(folded_at.is_none(), "{count} buttons came back at {width}");
                    // While they are drawn nothing else has given way (the head without them is whole too), and no button of the head's
                    // own is behind the `...`; the room the name has is what the buttons leave of it.
                    assert_eq!(HeaderFit { plugins: ChipFit::Hidden, heading_max: without.heading_max, ..with }, without, "{count} buttons at {width}");
                    assert_eq!(with.buttons, Buttons::Full);
                    assert!(with.heading_max <= without.heading_max, "the name has the less room for them at {width}");
                    assert!(with.heading_max >= 36.0, "the name keeps room at {width}");
                }
                assert!(folded_at.is_some(), "{count} buttons have to fold in a narrow head");
            }
        }
        // More of them fold at a width where fewer still stand.
        let at = |count: usize| (100..1700).rev().find(|width| header_fit_with(*width as f32, a_crowded_head(), count).plugins == ChipFit::Hidden).unwrap();
        assert!(at(12) > at(4) && at(4) > at(1), "{} {} {}", at(12), at(4), at(1));
        // None at all is the head of today: one that was whole at 860 still is, and loses what it did at 520.
        let (wide, middle) = (header_fit_with(860.0, an_agent_head(), 0), header_fit_with(520.0, an_agent_head(), 0));
        assert_eq!((wide.sentence, middle.sentence, wide.plugins), (ChipFit::Full, ChipFit::Hidden, ChipFit::Hidden));
    }

    #[test]
    fn a_button_of_a_plugin_folds_before_any_button_the_head_has_and_leaves_the_order_of_the_others_as_it_was() {
        let head = a_crowded_head();
        let gives_way = |count: usize| {
            let mut order: Vec<&'static str> = Vec::new();
            let mut prev = header_fit_with(1700.0, head, count);
            for width in (100..1700).rev() {
                let cur = header_fit_with(width as f32, head, count);
                let mut note = |name: &'static str, was: bool, now: bool| {
                    if was && !now {
                        order.push(name);
                    }
                };
                note("plugins", prev.plugins != ChipFit::Hidden, cur.plugins != ChipFit::Hidden);
                note("sentence", prev.sentence != ChipFit::Hidden, cur.sentence != ChipFit::Hidden);
                note("branch", prev.branch != ChipFit::Hidden, cur.branch != ChipFit::Hidden);
                note("silence", prev.silence != ChipFit::Hidden, cur.silence != ChipFit::Hidden);
                note("suggestion", prev.suggestion != ChipFit::Hidden, cur.suggestion != ChipFit::Hidden);
                note("zoomed", prev.zoomed != ChipFit::Hidden, cur.zoomed != ChipFit::Hidden);
                note("buttons", prev.buttons == Buttons::Full, cur.buttons == Buttons::Full);
                note("folder", prev.folder != ChipFit::Hidden, cur.folder != ChipFit::Hidden);
                note("state", prev.state != ChipFit::Hidden, cur.state != ChipFit::Hidden);
                note("form", prev.form != ChipFit::Hidden, cur.form != ChipFit::Hidden);
                prev = cur;
            }
            order
        };
        let without = gives_way(0);
        let with = gives_way(3);
        assert_eq!(with.first(), Some(&"plugins"), "{with:?}");
        assert_eq!(with[1..], without[..], "the others fold in the order they did: {with:?} against {without:?}");
        assert!(with.iter().position(|piece| *piece == "plugins") < with.iter().position(|piece| *piece == "buttons"), "before the head's buttons");
        // At the width where the head's own buttons are still all there, the plugin's are gone first.
        let width = (100..1700).find(|width| header_fit_with(*width as f32, head, 3).plugins != ChipFit::Hidden).unwrap();
        assert!(header_fit_with((width - 1) as f32, head, 3).buttons == Buttons::Full, "the narrower head still has the head's own buttons");
    }

    #[test]
    fn a_pane_menu_line_for_a_plugin_button_runs_the_same_command_the_button_does() {
        let button = plugins::ButtonView {
            plugin: "demo".into(),
            plugin_name: "Demo".into(),
            action: "refresh".into(),
            title: "Refresh".into(),
            icon: "reload".into(),
        };
        let rows = plugins::plugin_menu_rows(std::slice::from_ref(&button));
        assert_eq!(
            rows,
            vec![(
                "Refresh \u{b7} Demo".to_string(),
                "plugin-demo-refresh".to_string(),
                HeaderMenuDo::Plugin { plugin: "demo".into(), action: "refresh".into() },
                true
            )]
        );
        assert_eq!(button.pane_probe(), "pane-plugin-demo-refresh");
        assert!(plugins::plugin_menu_rows(&[]).is_empty());
    }

    /// The head of a Thread as the study draws it for Claude Code: a name of 11 letters, the folder and the branch, a sentence to say,
    /// the switch to the Terminal; the pane is alone in its tab. It has the sign of Find, as every pane that shows a Thread does.
    fn a_thread_head() -> HeaderChips {
        HeaderChips { heading_chars: 11, form: true, folder_chars: 16, branch_chars: 4, sentence_chars: 40, find: true, ..Default::default() }
    }

    /// The heads of the tests of the sign of Find: all of them show a Thread, and so have the sign to give up.
    fn heads_with_the_sign() -> [(&'static str, HeaderChips); 5] {
        [
            ("every chip a head has", HeaderChips { find: true, ..a_crowded_head() }),
            ("omp in a repository", HeaderChips { find: true, ..an_agent_head() }),
            ("a thread that waits for a person", HeaderChips { heading_chars: 11, form: true, state_chars: Some(9), zoomable: true, find: true, ..Default::default() }),
            ("claude code in a repository", a_thread_head()),
            ("a name and nothing else", HeaderChips { heading_chars: 3, find: true, ..Default::default() }),
        ]
    }

    #[test]
    fn the_sign_of_find_is_the_first_thing_the_head_gives_up_and_the_head_that_lost_it_is_the_head_that_never_had_it() {
        for (name, head) in heads_with_the_sign() {
            let bare = HeaderChips { find: false, ..head };
            for count in [0usize, 3] {
                let mut folded_at = None;
                for width in (100..1700).rev() {
                    let (with, without) = (header_fit_with(width as f32, head, count), header_fit_with(width as f32, bare, count));
                    assert_eq!(without.find, ChipFit::Hidden, "{name}: a pane that shows no Thread has no sign");
                    if with.find == ChipFit::Hidden {
                        // The head that lost it is the head that never had it: every piece, and the room the name has.
                        assert_eq!(with, without, "{name}, {count} plugin buttons, folded at {width}");
                        folded_at.get_or_insert(width);
                        continue;
                    }
                    assert!(folded_at.is_none(), "{name}: the sign came back at {width}");
                    // While it is drawn nothing else has given way (the head without it is whole too, plugins included), and the name has the
                    // less room for it.
                    assert_eq!(HeaderFit { find: ChipFit::Hidden, heading_max: without.heading_max, ..with }, without, "{name}, {count} plugin buttons, at {width}");
                    assert_eq!((with.buttons, with.plugins == ChipFit::Hidden), (Buttons::Full, count == 0), "{name} at {width}");
                    assert!(with.heading_max <= without.heading_max && with.heading_max >= 36.0, "{name}: the room of the name at {width}");
                    // And the name keeps its words and the caret of a door after them: the sign never cuts what the head showed whole.
                    let words = (head.heading_chars as f32 * 7.4 + 5.0).clamp(30.0, 96.0);
                    assert!(with.heading_max >= words + NAME_CARET, "{name}: the name has {} points at {width}, its words {words} and a caret {NAME_CARET}", with.heading_max);
                }
                assert!(folded_at.is_some(), "{name}: the sign has to fold in a narrow head");
            }
        }
    }

    /// Pins where the sign gives way: the widest pane that has none, for each head, without the buttons of plugins and with three. A head that
    /// has the agent's sentence needs the most (the sentence is what the head had before the sign, and keeps its room); one with a name and
    /// nothing else needs the least. Each of these numbers moves with a number of the table above (`FIND_BUTTON`, `GAP`, the room of a sentence).
    #[test]
    fn the_sign_of_find_gives_way_in_a_pane_that_is_too_narrow_for_it_and_for_what_the_head_had_before() {
        let widest_without = |head: HeaderChips, count: usize| (100..1700).rev().find(|width| header_fit_with(*width as f32, head, count).find == ChipFit::Hidden).unwrap();
        let wanted = [
            // (head, the widest pane with no sign, the same with three buttons of plugins)
            // A head of a pane that has company has one button more since `build81` (the picture in picture, 24 and its gap of 2), so the
            // two that say `zoomable` need 26 points more than they did (1420 and 440); the three of a pane alone in its tab do not.
            // Mended to the new fact (`build133` t4, rule 8): the buttons stand 4 apart, not 2 (`design::rhythm::BETWEEN_BUTTONS`), so a head with
            // company (six buttons, five gaps) needs 10 points more and one alone in its tab (four buttons, three gaps) 6, and a button of a plugin
            // takes 28 where it took 26.
            // Mended to the new fact (build157, item 2): the word of what runs is `12 processes`, 12 points wider than `12 running` was, and the head
            // that has every chip is the one that has it.
            ("every chip a head has", 1468, 1552),
            ("omp in a repository", 585, 669),
            ("a thread that waits for a person", 476, 560),
            ("claude code in a repository", 641, 725),
            ("a name and nothing else", 251, 335),
        ];
        for ((name, head), (words, plain, plugged)) in heads_with_the_sign().into_iter().zip(wanted) {
            assert_eq!(name, words);
            assert_eq!(widest_without(head, 0), plain, "{name}");
            assert_eq!(widest_without(head, 3), plugged, "{name}, with three buttons of plugins");
            // Each button of a plugin takes 26 points, and in front of the sign: it is the plugins that the head keeps for it.
            assert_eq!(plugged - plain, 3 * PLUGIN_BUTTON as usize, "{name}");
            // One point wider and it is there, whole; at the width it is not, the head is as if no Thread were in the pane.
            assert_eq!(header_fit(plain as f32 + 1.0, head).find, ChipFit::Full, "{name}");
            assert_eq!(header_fit(plain as f32, head), header_fit(plain as f32, HeaderChips { find: false, ..head }), "{name}");
        }
        // The agent's sentence is what puts the sign out of a pane of 600: the same head without a sentence has it from 474 (468 while the buttons stood 2 apart).
        let quiet = HeaderChips { sentence_chars: 0, ..a_thread_head() };
        assert_eq!((widest_without(quiet, 0), widest_without(a_thread_head(), 0)), (473, 641));
    }

    #[test]
    fn the_sign_of_find_folds_before_a_plugins_button_and_before_any_piece_the_head_has_and_leaves_their_order_as_it_was() {
        let head = a_thread_head();
        let gives_way = |find: bool, count: usize| {
            let head = HeaderChips { find, ..head };
            let mut order: Vec<&'static str> = Vec::new();
            let mut prev = header_fit_with(1700.0, head, count);
            for width in (100..1700).rev() {
                let cur = header_fit_with(width as f32, head, count);
                let mut note = |name: &'static str, was: bool, now: bool| {
                    if was && !now {
                        order.push(name);
                    }
                };
                note("find", prev.find != ChipFit::Hidden, cur.find != ChipFit::Hidden);
                note("plugins", prev.plugins != ChipFit::Hidden, cur.plugins != ChipFit::Hidden);
                note("sentence", prev.sentence != ChipFit::Hidden, cur.sentence != ChipFit::Hidden);
                note("branch", prev.branch != ChipFit::Hidden, cur.branch != ChipFit::Hidden);
                note("buttons", prev.buttons == Buttons::Full, cur.buttons == Buttons::Full);
                note("folder", prev.folder != ChipFit::Hidden, cur.folder != ChipFit::Hidden);
                note("form", prev.form != ChipFit::Hidden, cur.form != ChipFit::Hidden);
                prev = cur;
            }
            order
        };
        for count in [0usize, 3] {
            let (with, without) = (gives_way(true, count), gives_way(false, count));
            assert_eq!(with.first(), Some(&"find"), "{count} plugin buttons: {with:?}");
            assert_eq!(with[1..], without[..], "{count} plugin buttons: the others fold in the order they did: {with:?} against {without:?}");
        }
    }

    #[test]
    fn a_pane_that_shows_no_thread_has_no_sign_of_find_at_any_width() {
        for head in [an_agent_head(), a_crowded_head(), HeaderChips::default()] {
            for width in 100..1700 {
                assert_eq!(header_fit_with(width as f32, head, 2).find, ChipFit::Hidden, "{head:?} at {width}");
            }
        }
    }

    /// The heads of the tests of the chip that says whose helper a pane is (`parent_chars`: the letters of its Manager's name).
    fn heads_with_a_manager() -> [(&'static str, HeaderChips); 4] {
        [
            ("every chip a head has", HeaderChips { parent_chars: 6, ..a_crowded_head() }),
            ("omp in a repository", HeaderChips { parent_chars: 6, ..an_agent_head() }),
            ("claude code in a repository", HeaderChips { parent_chars: 14, ..a_thread_head() }),
            ("a name and nothing else", HeaderChips { heading_chars: 3, parent_chars: 6, ..Default::default() }),
        ]
    }

    #[test]
    fn the_chip_of_a_helpers_manager_and_the_button_to_tab_are_the_first_things_the_head_gives_up_and_the_head_that_lost_one_is_the_head_that_never_had_it() {
        for (name, head) in heads_with_a_manager() {
            let bare = HeaderChips { parent_chars: 0, ..head };
            // The chip of a helper in a tab of its own, and the button of one beside its Manager: a head has the one or the other.
            for (door, with_door) in [("chip", head), ("button", HeaderChips { to_tab: true, ..bare })] {
                let drawn = |fit: &HeaderFit| fit.parent != ChipFit::Hidden || fit.to_tab != ChipFit::Hidden;
                let mut folded_at = None;
                for width in (100..1700).rev() {
                    let (with, without) = (header_fit_with(width as f32, with_door, 0), header_fit_with(width as f32, bare, 0));
                    assert!(!drawn(&without), "{name}: a head with no Manager has neither");
                    if !drawn(&with) {
                        // The head that lost it is the head that never had it: every piece, and the room the name has.
                        assert_eq!(with, without, "{name}, the {door} folded at {width}");
                        folded_at.get_or_insert(width);
                        continue;
                    }
                    assert!(folded_at.is_none(), "{name}: the {door} came back at {width}");
                    // While it is drawn nothing else has given way, and the name has the less room for it.
                    assert_eq!(
                        HeaderFit { parent: ChipFit::Hidden, to_tab: ChipFit::Hidden, heading_max: without.heading_max, ..with },
                        without,
                        "{name}, the {door} at {width}"
                    );
                    assert_eq!(with.buttons, Buttons::Full, "{name}: the head's buttons are all there while the {door} is, at {width}");
                    assert!(with.heading_max <= without.heading_max && with.heading_max >= 36.0, "{name}: the room of the name at {width}");
                }
                assert!(folded_at.is_some(), "{name}: the {door} has to fold in a narrow head");
            }
        }
    }

    #[test]
    fn a_longer_name_of_a_manager_asks_for_the_room_of_its_letters_up_to_fourteen_and_not_beyond() {
        let widest_without = |head: HeaderChips| (100..1700).rev().find(|width| header_fit(*width as f32, head).parent == ChipFit::Hidden).unwrap();
        let head = a_thread_head();
        let (six, fourteen, thirty) =
            (widest_without(HeaderChips { parent_chars: 6, ..head }), widest_without(HeaderChips { parent_chars: 14, ..head }), widest_without(HeaderChips { parent_chars: 30, ..head }));
        assert!(fourteen > six, "eight letters more are 46 points more: {six} and {fourteen}");
        assert!(((fourteen - six) - (8.0 * LETTER) as i32).abs() <= 2, "by the letters it counts: {six} and {fourteen}");
        assert_eq!(thirty, fourteen, "a name longer than the chip holds is cut by the chip and asks for no more");
        // One point wider and the chip is there, whole; at the width it is not, the head is as if the pane had no Manager.
        assert_eq!(header_fit(six as f32 + 1.0, HeaderChips { parent_chars: 6, ..head }).parent, ChipFit::Full);
        assert_eq!(header_fit(six as f32, HeaderChips { parent_chars: 6, ..head }), header_fit(six as f32, head));
    }

    #[test]
    fn a_pane_that_has_no_manager_has_neither_the_chip_nor_the_button_at_any_width() {
        for head in [an_agent_head(), a_crowded_head(), a_thread_head(), HeaderChips::default()] {
            for width in 100..1700 {
                let fit = header_fit_with(width as f32, head, 2);
                assert_eq!((fit.parent, fit.to_tab), (ChipFit::Hidden, ChipFit::Hidden), "{head:?} at {width}");
            }
        }
    }
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "pane_view_tips_tests.rs"]
mod tips_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "pane_view_find_tests.rs"]
mod find_tests;

#[cfg(all(test, feature = "offscreen"))]
#[path = "pane_view_asleep_tests.rs"]
mod asleep_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "pane_view_quiet_tests.rs"]
mod quiet_tests;
#[cfg(all(test, feature = "offscreen"))]
#[path = "pane_view_rest_tests.rs"]
mod rest_tests;

#[cfg(test)]
#[path = "pane_view_veil_words_tests.rs"]
mod veil_words_tests;

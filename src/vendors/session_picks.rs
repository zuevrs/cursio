//! What a session's own record says its picks are now, and the flag that starts an agent's screen in the Thread's mode.
//!
//! A switch between an agent's own screen and its Thread drops the one and starts the other on the same session. What a person picked on one side (the model, how much
//! it thinks, the mode) has to be what the other side shows and uses. The Thread's picks go to the screen on its start line (`terminal_picks` for the model and the level,
//! the mode flag here). What came back was wrong: the pane held Cursio's memory of the Thread's last picks and asked the Thread that returned for them, so a model, a level
//! or a mode that the person changed ON THE SCREEN was put back to what it was before they went there, and a Thread that opened on a screen's session showed only what
//! its agent answered. The agent's own record of the session knows better. A card says where that record is and how it is read (`Record`); what a reader finds that
//! was written AFTER the screen began is what the person did there (`Found`), and it is laid over what the pane held (`Found::over`): a pick that was not touched on the
//! screen stays what the Thread had, a pick that was is what the screen says. A word that the agent only RAN with (a reply's model id, a prompt's permission mode: `Pick::Ran`)
//! changes a held pick only where it names another choice of the Thread's own list. Where the agent's own answer to `session/load` already says it, nothing is asked at all
//! (`fork_carry::to_repeat` compares with what the Thread has). A mode that was chosen before the agent's first message is in no file for two of them (Cursor Agent's chat and OpenCode's
//! session are made by that message), and the words on the screen's own foot say it (`mode_on_screen`).
//!
//! Nothing is written to an agent's file and no agent is run: the files are read as they lie, and OpenCode's database through `sqlite3` with `-readonly`, within a second
//! (`session_picks_read`). A reading that fails for any reason finds nothing, and what the pane held is asked for as it always was.

use crate::chat::{Choose, Setting};
use crate::sessions::Product;
use std::path::Path;
use std::time::SystemTime;

/// How an agent's own files say what a session's picks are now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Record {
    /// omp's and pi's session file: a `model_change` line (`provider`, `modelId`) and a `thinking_level_change` line (`thinkingLevel`) for each change, each with its time.
    PiLines,
    /// Claude Code's transcript: a reply after the screen began is the model the adapter's answer carries, a prompt's `permissionMode` is the mode it carries, and a `/model` or
    /// `/effort` typed with a word after it says that word (what the adapter cannot know).
    ClaudeLines,
    /// Codex's rollout: the `turn_context` of each turn (`model`, `effort`).
    CodexLines,
    /// OpenCode's database (the newest user message of the session: `model`, `agent`, the variant) and `model.json` in its state folder (the model picked last and the variant
    /// of each model, written the moment a pick is made on the screen).
    OpenCodeStore,
    /// Cursor Agent's folder: the chat's own store (`meta`'s one row: the `mode` and the `lastUsedModel` it ran with, read through `sqlite3`) with the `meta.json` beside it (when the last
    /// turn was), and `cli-config.json`, where the screen writes the model that is picked and its parameters (how much it thinks) the moment a pick is made in its menu.
    CursorStore,
    /// dsh's session log (`session.v3.jsonl.zstd`): the request that its newest turn made says the model and the level it ran with. The shape of that request was not seen on a real log,
    /// so a log that does not have it finds nothing.
    DshLog,
    /// Droid's `<id>.settings.json` in its sessions folder (one JSON object, rewritten whenever the session changes): the `model`, the `reasoningEffort` and the `autonomyMode`, which is the
    /// Thread's own mode id word for word. It has no time in it, so the time the file was written says whether the screen touched it (SEEN, `session_picks_newer`).
    DroidSettings,
    /// Devin's `sessions.db` (SQLite) read through `sqlite3 -readonly` like OpenCode's: the `model` and the `agent_mode` of the session's row, which is the Thread's own mode id, and when it
    /// was last active.
    DevinStore,
    /// Grok's session folder (`sessions/<folder>/<id>/`): the `current_model_id` of its `summary.json` and the model of the newest `turn_started` of its `events.jsonl`. Its Thread has no
    /// mode to lay a permission state on, so only the model is read.
    GrokSession,
    /// Gemini CLI's chat file (`tmp/<project>/chats/session-<time>-<first eight of the id>.jsonl`): the `model` of its newest `gemini` line, the one that answered, which is a word that
    /// the agent RAN with (`Pick::Ran`). Its mode and level live in the process and are in no file.
    GeminiChats,
    /// Hermes Agent's `state.db` (SQLite): the `model` of the session's row, with the provider it ran through, as its Thread names a model (`custom:glm-5.3-flash`). Its mode and level leave
    /// no trace there.
    HermesStore,
}

/// The flag with which an agent's CLI takes the mode its Thread was in, and the words of the Thread's modes it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeFlag {
    /// The flag, as the agent's own `--help` writes it (`--permission-mode`).
    pub flag: &'static str,
    /// The Thread's mode ids that go on the line, each with the word the flag takes for it. A mode that is not here (the agent's own default, one that raises power) is no flag.
    pub words: &'static [(&'static str, &'static str)],
    /// Whether any other one-word id goes on the line as it stands: OpenCode's modes ARE the names of its agents, and `--agent` takes a name.
    pub any_word: bool,
}

impl ModeFlag {
    fn word_for(&self, mode: &str) -> Option<&'static str> {
        self.words.iter().find(|(id, _)| *id == mode).map(|(_, word)| *word)
    }
}

/// What a card says of the picks of a session: how to read what a person did on the agent's screen, and how the screen is started in the Thread's mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SessionPicks {
    /// How the agent's files are read. None where nothing readable was seen: the pane's held picks stand.
    pub record: Option<Record>,
    /// The flag that starts the screen in the Thread's mode, where the agent's help names one and the Thread's mode ids are words of it.
    pub mode: Option<ModeFlag>,
}

/// An agent with no reader and no flag: a switch carries what the pane held, and the screen begins in the agent's own mode.
pub const NO_PICKS: SessionPicks = SessionPicks { record: None, mode: None };

impl SessionPicks {
    /// The words that go on the line after the agent's program for the mode of `picks`: the flag and the card's word, none where the card has no flag, the Thread has no mode, or the
    /// mode is not one the card names. Every word is quoted for the shell where the line is made (`Product::terminal_with_in`), and a mode that is not a plain word never reaches it.
    pub fn mode_words(&self, picks: &[Setting]) -> Vec<String> {
        let Some(flag) = &self.mode else { return Vec::new() };
        let Some(pick) = picks.iter().find(|pick| Kind::Mode.is(pick)) else { return Vec::new() };
        let mode = pick.current.trim();
        // The first of an agent's own modes is the one that it begins with: no flag for it (OpenCode's `build`).
        let begins_with = pick.choices.first().is_some_and(|first| first.value == mode);
        match flag.word_for(mode).or_else(|| (flag.any_word && !begins_with && is_a_word(mode)).then_some(mode)) {
            Some(word) => vec![flag.flag.to_string(), word.to_string()],
            None => Vec::new(),
        }
    }
}

/// A plain word: letters, digits and `-_.`, not beginning with a hyphen (a CLI would take it for a flag), and not the agent's own `default`.
fn is_a_word(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && !value.starts_with('-')
        && !value.eq_ignore_ascii_case("default")
        && value.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '.'))
}

/// Which of a Thread's options a pick is of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Model,
    Effort,
    Mode,
}

impl Kind {
    /// The words of an option's category (`model`, `thought_level`, `mode`: the protocol's own).
    fn category(self) -> &'static str {
        match self {
            Kind::Model => "model",
            Kind::Effort => "thought_level",
            Kind::Mode => "mode",
        }
    }

    /// Whether `setting` is the option of this kind: by its category, or, where the agent names none, by the id that it gives it (the same word).
    pub(crate) fn is(self, setting: &Setting) -> bool {
        setting.category == self.category() || (setting.category.is_empty() && setting.id == self.category())
    }

    /// An option of this kind that a reading made: it names no id (the Thread that is not up yet has not said them), and is matched to the Thread's own by its category.
    fn made(self, current: &str) -> Setting {
        Setting { id: String::new(), name: String::new(), category: self.category().to_string(), current: current.to_string(), choices: Vec::new(), note: String::new() }
    }
}

/// What a reading says of one kind of pick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The value in force, in the agent's own words as its file has them: what the person set, or what the agent took when it began. It is the pick, whatever the pane held.
    Is(String),
    /// A word that the agent RAN with and that says no more than that (a reply's model id, a prompt's permission mode): the agent's own answer to `session/load` is read from the
    /// same record. It overrules a pick that the pane holds only where it names ANOTHER choice than the held one; a pane that holds none, or a model held as the agent's own
    /// `default` (or Gemini CLI's `auto`), is left to the answer, for a concrete model id cannot say that the person changed a `default` they never named (a mode is always a named one).
    Ran(String),
}

/// What a reader found that a person did on the agent's screen since it began: the kinds that were touched, and none of the others.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub model: Option<Pick>,
    pub effort: Option<Pick>,
    pub mode: Option<Pick>,
    /// Options that the agent's files name by the id the Thread gives them, each with the value in force: Cursor Agent keeps the parameters of its model (`effort`, `thinking`, `fast`) under
    /// the ids its Thread lists them by, and a model has more than one that says how much it thinks, which no kind can tell apart. Each is laid over the held option of that id by its exact value.
    pub named: Vec<(String, String)>,
}

impl Found {
    /// Nothing was found: what the pane held is asked for as it always was.
    pub fn is_empty(&self) -> bool {
        self.model.is_none() && self.effort.is_none() && self.mode.is_none() && self.named.is_empty()
    }

    /// `held` with what was found laid over it: a kind that is in force takes its value (named as the held option's own choice where one of them is it, else made as an option
    /// with no id, as an option that the pane did not hold is), and a word that the agent only ran with changes the held pick where it names another choice (see `Pick::Ran`).
    /// The options that were not found are as they were held, in the order they were held.
    pub fn over(&self, held: &[Setting]) -> Vec<Setting> {
        let mut settings = held.to_vec();
        for (kind, pick) in [(Kind::Model, &self.model), (Kind::Effort, &self.effort), (Kind::Mode, &self.mode)] {
            let Some(pick) = pick else { continue };
            let at = settings.iter().position(|setting| kind.is(setting));
            match (pick, at) {
                (Pick::Is(word), Some(at)) => {
                    let named = choice_for(word, &settings[at].choices, kind == Kind::Model).map(|choice| choice.value.clone());
                    match named {
                        Some(value) => settings[at].current = value,
                        // The held list does not name it: it goes on as the word the agent wrote, to be matched to the list of the Thread that comes back.
                        None => settings[at] = kind.made(word),
                    }
                }
                (Pick::Is(word), None) => settings.push(kind.made(word)),
                (Pick::Ran(word), Some(at)) => {
                    let held = &settings[at];
                    // A model held as the agent's own `default`, or as Gemini CLI's `auto` (its router answers with whichever model it chose for that turn), is the agent's to choose: what answered
                    // is not another pick of the person's.
                    let left_to_the_agent = kind == Kind::Model && ["default", "auto"].iter().any(|word| held.current.trim().eq_ignore_ascii_case(word));
                    if held.current.trim().is_empty() || left_to_the_agent {
                        continue;
                    }
                    let named = choice_for(word, &held.choices, kind == Kind::Model).filter(|choice| choice.value != held.current).map(|choice| choice.value.clone());
                    if let Some(named) = named {
                        settings[at].current = named;
                    }
                }
                (Pick::Ran(_), None) => {}
            }
        }
        for (id, value) in &self.named {
            match settings.iter().position(|setting| setting.id == *id) {
                // The held option takes the value only where it is one of its own choices; one that is not is left as the person had it.
                Some(at) => {
                    if settings[at].choices.is_empty() || settings[at].choices.iter().any(|choice| choice.value == *value) {
                        settings[at].current = value.clone();
                    }
                }
                None => settings.push(Setting { id: id.clone(), name: String::new(), category: String::new(), current: value.clone(), choices: Vec::new(), note: String::new() }),
            }
        }
        settings
    }
}

/// Where a reader looks, as the window knows it.
pub struct Look<'a> {
    /// The agent that is in front on the screen.
    pub product: Product,
    /// The folder the session was in.
    pub cwd: &'a Path,
    /// The session the Thread goes back to, as the agent wrote its id.
    pub session: &'a str,
    /// When the screen's program began: what the agent wrote before it is not what the person did there.
    pub since: SystemTime,
    /// Whether this is the only screen of the agent that the window knows of. OpenCode keeps the model that was picked last in ONE `model.json`, and Cursor Agent keeps its picked model in
    /// ONE `cli-config.json`, for the whole machine: any screen of the agent writes them, so with another one up they may as well be that one's. They are read for a screen that is alone
    /// and left out for one that is not (the session's own record, which only this screen writes, still is), so that no Thread is given a model the person chose somewhere else.
    pub alone: bool,
}

/// What the agent's own files say that the person did on its screen since it began, by the card's `Record`. Nothing where the card has no reader, the id is not a session id, or
/// anything at all goes wrong.
pub fn read(look: &Look) -> Found {
    let Some(record) = look.product.spec().session_picks.record else { return Found::default() };
    if !crate::sessions::valid_session_id(look.session) {
        return Found::default();
    }
    super::session_picks_read::read(record, look)
}

/// The mode that an agent's own screen SHOWS, in the Thread's words, for an agent whose card has a reader of its screen's text (the card's `Record` says which): Cursor Agent makes its
/// chat's store, and OpenCode its session in the database, with the FIRST message, so a mode chosen with Shift+Tab or Tab before it is in no file for `read` to find, and the words on
/// the screen are the only trace of it. None where the screen shows no mode (Cursor Agent draws none in its own mode), and for every other agent: its words are read for no other.
pub fn mode_on_screen(product: Product, screen: &str) -> Option<Pick> {
    use super::session_picks_cursor::{mode_on_footer, mode_on_opencode_footer, thread_mode};
    let mode = match product.spec().session_picks.record? {
        Record::CursorStore => mode_on_footer(screen).and_then(thread_mode),
        Record::OpenCodeStore => mode_on_opencode_footer(screen),
        _ => None,
    }?;
    Some(Pick::Is(mode.to_string()))
}

/// The choice of an option that a word read out of an agent's files names: the choice that has the word as its value; for a model, which a file names by its concrete id
/// (`claude-opus-4-5-20251101`, `openai/gpt-5.2-codex`), the choice whose own parts are the longest run of the id's parts (`opus`; `gpt-5.2-codex` over `gpt-5.2`), and none where two
/// are as long. Case does not matter.
pub fn choice_for<'a>(word: &str, choices: &'a [Choose], model: bool) -> Option<&'a Choose> {
    let word = word.trim();
    if word.is_empty() {
        return None;
    }
    if let Some(exact) = choices.iter().find(|choice| choice.value == word).or_else(|| choices.iter().find(|choice| choice.value.eq_ignore_ascii_case(word))) {
        return Some(exact);
    }
    if !model {
        return None;
    }
    let lower = word.to_ascii_lowercase();
    let parts_of = |text: &str| text.split(|ch: char| !ch.is_ascii_alphanumeric() && ch != '.').filter(|part| !part.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let parts = parts_of(&lower);
    // How many parts of the word the choice's value covers, as a run: none where its parts are not in the word one after another.
    let covers = |choice: &Choose| -> usize {
        let own = parts_of(&choice.value.to_ascii_lowercase());
        if own.is_empty() || choice.value.eq_ignore_ascii_case("default") {
            return 0;
        }
        if parts.windows(own.len()).any(|window| window == own.as_slice()) { own.len() } else { 0 }
    };
    let most = choices.iter().map(covers).max().filter(|most| *most > 0)?;
    let mut longest = choices.iter().filter(|choice| covers(choice) == most);
    let first = longest.next()?;
    longest.next().is_none().then_some(first)
}

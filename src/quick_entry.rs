//! What the quick-entry bar decides, with no window in it: who the words go to when the person has not said, the list of everyone they
//! could go to, the draft that survives Escape, what each key does, what a send comes to, and where the bar sits on a screen.
//! `quick_entry_ui` draws the bar and `shell/quick.rs` sends; both ask here, so that a unit test can say every rule.

#[cfg(any(not(windows), test))]
use crate::hotkey::{self, Hotkey};
use crate::rail::Look;
use crate::summon::Frame;
use crate::waiting::Key;
use std::path::{Path, PathBuf};

/// What a send to a pane has to know about it: a chat takes a message as a command of its own, a terminal program is typed into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Chat,
    Terminal,
}

/// What a waiting agent asks, as the bar can tell it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ask {
    pub question: String,
    pub choices: Vec<String>,
    /// Words can answer it. A menu that offers only its choices does not: a digit inside typed words would pick one of them.
    pub words: bool,
}

/// An agent that a message can be sent to now: a live pane of a computer that is open.
#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub pane: Key,
    pub name: String,
    /// Where it works: the tab, or the folder.
    pub place: Option<String>,
    pub kind: Kind,
    pub look: Look,
    /// How long it has been in this state: for a waiting agent, how long it has waited.
    pub secs: u64,
    pub ask: Option<Ask>,
}

/// Who the words go to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Agent { pane: Key, name: String, place: Option<String> },
    /// An agent that waits for an answer: what it asks, and the choices it offers, are on the bar.
    Waiting { pane: Key, name: String, place: Option<String>, ask: String, choices: Vec<String>, words: bool },
    /// A chat that starts in the project, with the words as its first message.
    NewChat { project: Option<String> },
    /// A task: a new Thread with the chip on `New worktree`, with the words as its first message.
    NewTask,
}

impl Target {
    /// The target an agent is: one that waits carries what it asks.
    pub fn of(agent: &Agent) -> Target {
        let (pane, name, place) = (agent.pane.clone(), agent.name.clone(), agent.place.clone());
        if agent.look != Look::Waiting {
            return Target::Agent { pane, name, place };
        }
        match &agent.ask {
            Some(ask) => Target::Waiting { pane, name, place, ask: ask.question.clone(), choices: ask.choices.clone(), words: ask.words },
            None => Target::Waiting { pane, name, place, ask: tr!("Needs you").to_string(), choices: Vec::new(), words: true },
        }
    }

    pub fn pane(&self) -> Option<&Key> {
        match self {
            Target::Agent { pane, .. } | Target::Waiting { pane, .. } => Some(pane),
            Target::NewChat { .. } | Target::NewTask => None,
        }
    }

    pub fn waits(&self) -> bool {
        matches!(self, Target::Waiting { .. })
    }

    /// What the chip and the list call it.
    pub fn label(&self) -> String {
        match self {
            Target::Agent { name, .. } | Target::Waiting { name, .. } => name.clone(),
            Target::NewChat { project: Some(project) } => tr_f!("New Thread in {project}", project = project),
            Target::NewChat { project: None } => tr!("New Thread").to_string(),
            Target::NewTask => tr!("New Task\u{2026}").to_string(),
        }
    }

    /// Where it is, in small words after the name: the tab or folder of an agent.
    pub fn place(&self) -> Option<&str> {
        match self {
            Target::Agent { place, .. } | Target::Waiting { place, .. } => place.as_deref().filter(|place| !place.is_empty()),
            Target::NewChat { .. } | Target::NewTask => None,
        }
    }

    /// What the empty field says.
    pub fn placeholder(&self) -> String {
        match self {
            Target::Waiting { name, .. } => tr_f!("Reply to {name}\u{2026}", name = name),
            _ => tr!("Ask an agent, reply to an ask, or start a new Thread\u{2026}").to_string(),
        }
    }
}

/// Who the words go to when the person has not picked: the agent that has waited longest for an answer, else the agent used last that is
/// still alive (`last_used`, the newest first), else a new chat in the project.
pub fn default_target(agents: &[Agent], last_used: &[Key], project: Option<&str>) -> Target {
    let mut longest: Option<&Agent> = None;
    for agent in agents.iter().filter(|agent| agent.look == Look::Waiting) {
        if longest.is_none_or(|best| agent.secs > best.secs) {
            longest = Some(agent);
        }
    }
    if let Some(agent) = longest {
        return Target::of(agent);
    }
    if let Some(agent) = last_used.iter().find_map(|key| agents.iter().find(|agent| &agent.pane == key)) {
        return Target::of(agent);
    }
    Target::NewChat { project: project.map(str::to_string) }
}

/// The targets in the three groups the list has, each in the order it is shown in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Groups {
    /// Waiting for you: the agent that has waited longest first.
    pub waiting: Vec<Target>,
    /// Running or idle agents: the agent used last first, then the others as they were given.
    pub running: Vec<Target>,
    /// Start new: a chat in the project, a worktree task.
    pub fresh: Vec<Target>,
}

impl Groups {
    /// Every row of the list, top to bottom: what a number in a name (`quick-entry-target-3`) and the arrow keys count in.
    pub fn rows(&self) -> Vec<Target> {
        self.waiting.iter().chain(&self.running).chain(&self.fresh).cloned().collect()
    }
}

pub fn groups(agents: &[Agent], last_used: &[Key], project: Option<&str>) -> Groups {
    // `sort_by_key` keeps the order of what compares equal: agents that tie stay as they were given.
    let mut waiting: Vec<&Agent> = agents.iter().filter(|agent| agent.look == Look::Waiting).collect();
    waiting.sort_by_key(|agent| std::cmp::Reverse(agent.secs));
    let mut running: Vec<&Agent> = agents.iter().filter(|agent| agent.look != Look::Waiting).collect();
    running.sort_by_key(|agent| last_used.iter().position(|key| *key == agent.pane).unwrap_or(usize::MAX));
    Groups {
        waiting: waiting.into_iter().map(Target::of).collect(),
        running: running.into_iter().map(Target::of).collect(),
        fresh: vec![Target::NewChat { project: project.map(str::to_string) }, Target::NewTask],
    }
}

/// The agents the bar has sent to, the newest first: where the next message goes when nothing waits.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Recent(Vec<Key>);

/// How many are remembered: a person does not have more agents than this at hand.
const REMEMBERED: usize = 24;

impl Recent {
    pub fn note(&mut self, key: &Key) {
        self.0.retain(|known| known != key);
        self.0.insert(0, key.clone());
        self.0.truncate(REMEMBERED);
    }

    pub fn keys(&self) -> &[Key] {
        &self.0
    }
}

/// The words that were written and not sent, and the files that were put with them: kept when the bar goes away without sending, gone
/// once they are sent.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Draft {
    text: String,
    chips: Chips,
}

impl Draft {
    /// The bar went away with these words in it. Spaces and nothing are no draft.
    pub fn keep(&mut self, text: &str) {
        self.text = if text.trim().is_empty() { String::new() } else { text.to_string() };
    }

    /// The bar went away with these files on it.
    pub fn keep_chips(&mut self, chips: Chips) {
        self.chips = chips;
    }

    /// A file that came to the bar while it was away (the picture of a frame): it is on the bar when it is back.
    pub fn add_chip(&mut self, chip: Chip) -> Added {
        self.chips.add(chip)
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn chips(&self) -> &Chips {
        &self.chips
    }

    /// The words, and the files, were sent.
    pub fn sent(&mut self) {
        self.text.clear();
        self.chips = Chips::default();
    }

    /// Words that were dictated after the bar went away (the last of what was said when it was closed): they go on the end of the draft.
    pub fn dictate(&mut self, words: &str) {
        let add = dictated(&self.text, words);
        self.text.push_str(&add);
    }
}

/// What is typed for words that were dictated, after `before` (the text in front of the place they go): a space first when that text does not
/// end with one, so that the first words do not run into what was typed, and a space after, so that the next words do not run into these.
pub fn dictated(before: &str, words: &str) -> String {
    let words = words.trim();
    if words.is_empty() {
        return String::new();
    }
    let space = if before.is_empty() || before.ends_with(char::is_whitespace) { "" } else { " " };
    format!("{space}{words} ")
}

// ---- files that go with the words ----------------------------------------------------------------------------------------------------

/// A file that goes with the words, as a chip of the bar shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chip {
    pub path: PathBuf,
    /// A picture is shown by a small picture of itself, any other file by a sheet.
    pub picture: bool,
    pub size: u64,
}

impl Chip {
    /// The chip of a file on this Mac. A folder is not one (only files go with a message), nor is what is not there.
    pub fn of(path: &Path) -> Result<Chip, String> {
        let name = name_of(path);
        let meta = std::fs::metadata(path).map_err(|_| tr_f!("{name} is not there", name = name))?;
        if !meta.is_file() {
            return Err(tr_f!("{name} is not a file: only files go with a message", name = name));
        }
        Ok(Chip { path: path.to_path_buf(), picture: crate::chat_ui::is_picture(path), size: meta.len() })
    }

    /// What the chip says: the name of the file.
    pub fn name(&self) -> String {
        name_of(&self.path)
    }
}

fn name_of(path: &Path) -> String {
    path.file_name().map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned())
}

/// The most files that go with one message: as many as a chat takes with its own.
pub const MOST_CHIPS: usize = 8;

/// What putting a file on the bar came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Added {
    New,
    /// It was on the bar already: it is not there twice.
    Again,
    /// There are as many as go with a message.
    Full,
}

/// The files on the bar, in the order they were put there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Chips(Vec<Chip>);

impl Chips {
    pub fn add(&mut self, chip: Chip) -> Added {
        if self.0.iter().any(|have| have.path == chip.path) {
            return Added::Again;
        }
        if self.0.len() >= MOST_CHIPS {
            return Added::Full;
        }
        self.0.push(chip);
        Added::New
    }

    /// Takes the chip at `at` off (its cross). Whether there was one.
    pub fn remove(&mut self, at: usize) -> bool {
        let there = at < self.0.len();
        if there {
            self.0.remove(at);
        }
        there
    }

    pub fn iter(&self) -> std::slice::Iter<'_, Chip> {
        self.0.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    #[cfg(test)]
    fn paths(&self) -> Vec<PathBuf> {
        self.0.iter().map(|chip| chip.path.clone()).collect()
    }
}

/// What the words go into, as far as a file is concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lands {
    /// A chat takes files with its message. `pictures` is false where its agent takes none.
    Chat { pictures: bool },
    /// A program in a terminal is typed to.
    Terminal,
    /// The words of a new task: the sheet takes words only.
    Words,
}

/// How the files go with the words.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Carry {
    /// With the message, as the chat's own field sends files.
    pub attach: Vec<PathBuf>,
    /// Typed after the words, as an agent is mentioned a file (`@path`, see `typed_words`).
    pub typed: Vec<PathBuf>,
}

/// How the files go with the words, or why they cannot. `far` is that the agent is on another computer, which cannot read a file of this
/// one; `who` is what the line that says so calls it. With no file there is nothing to decide (and nothing to refuse).
pub fn carry(lands: Lands, far: bool, who: &str, chips: &Chips) -> Result<Carry, String> {
    if chips.is_empty() {
        return Ok(Carry::default());
    }
    if far {
        return Err(tr_f!("{who} is on another computer, which cannot read a file from this one: take the files off to send", who = who));
    }
    let mut out = Carry::default();
    for chip in chips.iter() {
        match lands {
            Lands::Chat { pictures } => {
                if chip.size > crate::chat::MOST_FILE {
                    return Err(tr_f!("{} is larger than {} MB: take it off to send", chip.name(), crate::chat::MOST_FILE >> 20));
                }
                // An agent that takes no pictures is given the path of one in words, as the chat's own field offers it.
                if chip.picture && !pictures {
                    out.typed.push(chip.path.clone());
                } else {
                    out.attach.push(chip.path.clone());
                }
            }
            Lands::Terminal | Lands::Words => out.typed.push(chip.path.clone()),
        }
    }
    Ok(out)
}

/// The words with the paths after them as an agent is mentioned files, one space between (`base` is where the pane is: a path near it is
/// written from it): the paths alone when there are no words.
pub fn typed_words(text: &str, paths: &[PathBuf], base: &Path) -> String {
    let text = text.trim();
    if paths.is_empty() {
        return text.to_string();
    }
    let mentions = crate::files::mentions(paths, base, true);
    if text.is_empty() { mentions } else { format!("{text} {mentions}") }
}

// ---- what the bar has handed away for a moment -------------------------------------------------------------------------------------------

/// How a frame that the bar asked for ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Framed {
    Picture(PathBuf),
    /// Escape, a click, or the screen was not to be seen: nothing was taken.
    Cancelled,
    Failed(String),
}

/// What comes back to the bar from a frame: the file that is a new chip, and a line to say.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Back {
    pub chip: Option<PathBuf>,
    pub note: Option<String>,
}

/// What the bar has handed to something else and is to get back: the screen, for a frame to be drawn on it (the bar is away meanwhile, with
/// its draft kept), and the microphone, whose words are typed in the bar's field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capture {
    framing: bool,
    dictating: bool,
    /// The microphone has been open since the bar asked: only then is its closing the end of the bar's dictation.
    opened: bool,
    /// The bar went away while its dictation listened: the last words are still to come, and are for its draft.
    leaving: bool,
}

impl Capture {
    /// The frame button. False while a frame that the bar asked for is up: there is one at a time.
    pub fn frame(&mut self) -> bool {
        !std::mem::replace(&mut self.framing, true)
    }

    /// Whether a frame that the bar asked for is up (or its picture is being taken).
    pub fn framing(&self) -> bool {
        self.framing
    }

    /// The frame ended. What the bar is given when it comes back, or none when the bar did not ask for this frame (the frame of the
    /// shortcut goes to a pane, not to the bar).
    pub fn framed(&mut self, ended: Framed) -> Option<Back> {
        if !std::mem::take(&mut self.framing) {
            return None;
        }
        Some(match ended {
            Framed::Picture(path) => Back { chip: Some(path), note: None },
            Framed::Cancelled => Back::default(),
            Framed::Failed(why) => Back { chip: None, note: Some(why) },
        })
    }

    /// The microphone button: what is said is typed in the bar's field until the microphone is closed.
    pub fn dictate(&mut self) {
        self.dictating = true;
        self.opened = false;
        self.leaving = false;
    }

    /// Whether the words that were dictated are typed in the bar's field: when it asked for them and is up. Else they go where the
    /// keyboard is, as they always did.
    pub fn words_go_to_bar(&self, bar_up: bool) -> bool {
        self.dictating && bar_up
    }

    /// Whether the microphone is open now, said after each thing that moved the dictation on: its closing, after it was open, is the end of
    /// what the bar asked for.
    pub fn listening(&mut self, listening: bool) {
        if listening {
            self.opened = self.dictating;
            // A microphone that opens is another dictation: the last words of the one before are not to be waited for any more.
            self.leaving = false;
        } else if self.opened {
            self.dictating = false;
            self.opened = false;
        }
    }

    /// The bar went away. Its dictation goes with it, or the words would be typed where nobody asked: true when the microphone is open and
    /// is to be closed.
    pub fn bar_gone(&mut self, listening: bool) -> bool {
        self.opened = false;
        self.leaving = std::mem::take(&mut self.dictating) && listening;
        self.leaving
    }

    /// Whether words that are heard now are the last of what the bar's dictation was given, which it was closed in the middle of: they belong
    /// to the draft that was kept, and not to the pane that has the keyboard.
    pub fn words_go_to_draft(&self) -> bool {
        self.leaving
    }
}

/// The keys that are held with a key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods {
    pub cmd: bool,
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

/// What a key does in the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Send, and bring Cursio forward on that agent when `bring`.
    Send { bring: bool },
    /// A new line in the field (the field does it).
    Newline,
    OpenList,
    CloseList,
    /// Up or down in the list.
    Move(i32),
    /// The row of the list that is lit becomes the target.
    PickRow,
    /// The choice of the waiting ask, counted from 0.
    Choose(usize),
    /// The bar goes away, the draft stays.
    Close,
    /// The key is for the field.
    Pass,
}

/// What `key` (as GPUI names it: `enter`, `tab`, `escape`, `up`, `1`) does, given what the bar shows.
pub fn key(key: &str, mods: Mods, field_empty: bool, list_open: bool, target: &Target) -> Act {
    let bare = !(mods.cmd || mods.shift || mods.alt || mods.ctrl);
    if list_open {
        return match key {
            "down" if bare => Act::Move(1),
            "up" if bare => Act::Move(-1),
            "enter" => Act::PickRow,
            "escape" | "tab" if bare => Act::CloseList,
            _ => Act::Pass,
        };
    }
    match key {
        "enter" if mods.cmd => Act::Send { bring: true },
        "enter" if mods.shift => Act::Newline,
        "enter" => Act::Send { bring: false },
        "tab" if bare => Act::OpenList,
        "escape" => Act::Close,
        digit if bare && field_empty && digit.len() == 1 => match (digit.parse::<usize>(), target) {
            (Ok(n), Target::Waiting { choices, .. }) if (1..=choices.len()).contains(&n) => Act::Choose(n - 1),
            _ => Act::Pass,
        },
        _ => Act::Pass,
    }
}

/// What a send comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// The field is empty: there is nothing to send.
    Nothing,
    /// A message to an agent that works or is idle.
    Say { pane: Key, text: String },
    /// Words that answer what an agent asks.
    Reply { pane: Key, text: String },
    NewChat { text: String },
    NewTask { text: String },
    /// It cannot be sent as it stands: the bar says why in one line, and the draft stays.
    Refuse(String),
}

/// The key that sends what is written and opens the Thread to go on there: `⌘Return`, and on a PC `Ctrl+Enter` (`key` reads the bar's Command as the secondary modifier of
/// the system).
fn open_keys() -> &'static str {
    crate::keymap::live::chord_or("\u{2318}Return", "ctrl-enter")
}

/// What the foot of the bar says of its two keys: `Return send, ⌘Return send and open` on a Mac, and on a PC the same in a PC's words (`Enter send, Ctrl+Enter send and open`).
pub fn foot_words() -> String {
    tr_f!("{} send, {} send and open", crate::keymap::live::chord_or("Return", "enter"), open_keys())
}

/// What a send of `text` comes to for `target`; `files` is that files are on the bar, which can go alone, without words.
pub fn plan(target: &Target, text: &str, files: bool) -> Plan {
    let text = text.trim().to_string();
    if text.is_empty() && !files {
        return Plan::Nothing;
    }
    match target {
        Target::Agent { pane, .. } => Plan::Say { pane: pane.clone(), text },
        // What an agent asks is answered in words (or by a choice): a file is no answer, and does not go with one.
        Target::Waiting { name, .. } if files => {
            Plan::Refuse(tr_f!("A reply to {name} takes words only: take the files off to answer, or send them when it has answered", name = name))
        }
        Target::Waiting { pane, name, choices, words, .. } => {
            if *words {
                Plan::Reply { pane: pane.clone(), text }
            } else if choices.is_empty() {
                Plan::Refuse(tr_f!("{name} asks in its Thread: open it with {} to answer", open_keys(), name = name))
            } else {
                let from_to = if choices.len() == 1 { "1".to_string() } else { format!("1-{}", choices.len()) };
                Plan::Refuse(tr_f!("{name} asks to choose: press {from_to}, or answer in Cursio", name = name, from_to = from_to))
            }
        }
        Target::NewChat { .. } => Plan::NewChat { text },
        Target::NewTask => Plan::NewTask { text },
    }
}

/// Whether words can answer what a pane asks. A chat's form takes them where it has a place to write (they go to the chat as its own
/// reply: the paste of the rail's reply would not answer it), and its permission is answered by its choices. A terminal's menu takes words
/// when it asks for text, and one that offers choices alone does not (a digit inside typed words would pick one of them).
pub fn words_answer(kind: Kind, choices: &[String], typed: bool, free_text: bool) -> bool {
    match kind {
        Kind::Chat => free_text,
        Kind::Terminal => choices.is_empty() || typed || free_text,
    }
}

// ---- the key that opens the bar ------------------------------------------------------------------------------------------------------

/// What the config's `[quick_entry] key` comes to.
#[cfg(any(not(windows), test))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WantedKey {
    /// Empty: there is no key, and the icon, the menu and the palette open the bar.
    None,
    Key(Hotkey),
    /// It is written in a way that is not a shortcut: why.
    Invalid(String),
}

#[cfg(any(not(windows), test))]
pub fn wanted_key(spec: &str) -> WantedKey {
    if spec.trim().is_empty() {
        return WantedKey::None;
    }
    match hotkey::parse(spec) {
        Ok(key) => WantedKey::Key(key),
        Err(why) => WantedKey::Invalid(why),
    }
}

/// What the menu and the settings say when the system does not give the key (`error` is what it answered), and when the file writes it
/// as something that is not a key: a line, as the lines of the other shortcuts are.
#[cfg(any(not(windows), test))]
pub fn key_problem(key: &WantedKey, error: &str) -> Option<String> {
    match key {
        WantedKey::None => None,
        WantedKey::Key(key) => Some(tr_f!("Quick Entry: {} is not available: {error}", key.describe(), error = error)),
        WantedKey::Invalid(why) => Some(tr_f!("Quick Entry: the shortcut in the settings is not valid: {why}", why = why)),
    }
}

// ---- who has the keyboard afterwards -----------------------------------------------------------------------------------------------

/// Who is given the keyboard when the bar goes away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hands {
    /// Cursio's own window, which had it when the bar was asked for.
    Window,
    /// The program the user was in: Cursio's window was away, and the bar made the app come to the front.
    Front,
    /// Nobody is asked: Cursio comes forward by itself, or the user is in another program and stays there, or nothing has a keyboard.
    Nobody,
}

/// What is done with the keyboard when the bar goes away. A script has no keyboard to give; a bar that was left with Command and Return
/// is followed by Cursio's own window; the rest gives it back to where it was.
pub fn hands_back(window_had_keyboard: bool, window_shown: bool, bringing: bool, scripted: bool) -> Hands {
    if scripted || bringing {
        Hands::Nobody
    } else if window_had_keyboard {
        Hands::Window
    } else if !window_shown {
        Hands::Front
    } else {
        Hands::Nobody
    }
}

// ---- where the bar is ---------------------------------------------------------------------------------------------------------------

/// The card's width, in points.
pub const WIDTH: f64 = 680.0;
/// The room round the card, inside the window, for its shadow.
pub const MARGIN: f64 = 24.0;
/// How far down the screen the card's top is, as a share of the screen's height.
pub const DOWN: f64 = 0.28;
/// The height of a line of the field, and the most it grows to.
pub const LINE: f64 = 24.0;
pub const MOST_LINES: usize = 5;
/// The most the card is high (the field at its tallest, the line of the ask, two rows of file chips, the row of buttons) and the most the list
/// under it is.
pub const CARD_MOST: f64 = 280.0;
pub const LIST_MOST: f64 = 340.0;
/// The space between the card and the list.
pub const GAP: f64 = 8.0;

/// The field, for this many lines: one to five, and no more than 120 points.
pub fn field_height(lines: usize) -> f64 {
    LINE * lines.clamp(1, MOST_LINES) as f64
}

/// A length of the bar, in design points, as the real points that it is drawn at (`scale::lens`): the bar follows the scale of the interface (`quick_entry_ui` takes its `px` from
/// `scale`), and the window that holds it, which is made in real points, has to be as big as what it holds at that scale and not at a hundred per cent.
fn real(points: f64) -> f64 {
    f64::from(crate::scale::lens(points as f32))
}

/// The window: the card, the list under it at its longest, and the room round them, in real points at the scale of the interface. It never changes size: what is not card is clear.
pub fn window_height() -> f64 {
    real(MARGIN) + real(CARD_MOST) + real(GAP) + real(LIST_MOST) + real(MARGIN)
}

/// The window on this screen (the whole frame of the one the pointer is on, in the system's coordinates): as wide as the card and its
/// room, the card centred and its top `DOWN` of the way down, moved up where the window would end below the screen, and no taller than the screen: where the bar at
/// its scale is taller than that (a laptop of 768 points from 125 per cent up), the list gives up what the window has not got and scrolls inside it (`quick_entry_ui`).
pub fn bar_frame(screen: Frame, height: f64) -> Frame {
    let height = if screen.h > 0.0 { height.min(screen.h) } else { height };
    let w = real(WIDTH) + 2.0 * real(MARGIN);
    let card_top = screen.y + screen.h * (1.0 - DOWN);
    let y = (card_top + real(MARGIN) - height).max(screen.y);
    let y = if y + height > screen.y + screen.h { screen.y + screen.h - height } else { y };
    Frame { x: screen.x + (screen.w - w) / 2.0, y, w, h: height }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key_of(n: u32) -> Key {
        (None, n)
    }

    fn agent(n: u32, name: &str, look: Look, secs: u64) -> Agent {
        Agent { pane: key_of(n), name: name.to_string(), place: Some(format!("tab{n}")), kind: Kind::Chat, look, secs, ask: None }
    }

    fn asking(n: u32, name: &str, secs: u64, question: &str, choices: &[&str], words: bool) -> Agent {
        let ask = Ask { question: question.to_string(), choices: choices.iter().map(|choice| choice.to_string()).collect(), words };
        Agent { ask: Some(ask), ..agent(n, name, Look::Waiting, secs) }
    }

    fn plain(n: u32, name: &str) -> Target {
        Target::Agent { pane: key_of(n), name: name.to_string(), place: Some(format!("tab{n}")) }
    }

    /// The foot of the bar and the refusal that tells a person to open the Thread say the keys of the system: a Mac's as they were, and on a PC `Enter` and `Ctrl+Enter`.
    #[test]
    fn the_foot_and_the_refusal_say_the_keys_of_the_system_and_a_pc_has_no_glyph_of_a_macs() {
        let waiting = Target::Waiting { pane: key_of(1), name: "Claude".into(), place: None, ask: "Run it?".into(), choices: vec![], words: false };
        let refusal = |target: &Target| match plan(target, "go", false) {
            Plan::Refuse(said) => said,
            other => panic!("not a refusal: {other:?}"),
        };
        assert_eq!(foot_words(), "Return send, \u{2318}Return send and open");
        assert_eq!(refusal(&waiting), "Claude asks in its Thread: open it with \u{2318}Return to answer");
        crate::keymap::windows::as_a_pc(|| {
            assert_eq!(foot_words(), "Enter send, Ctrl+Enter send and open");
            assert_eq!(refusal(&waiting), "Claude asks in its Thread: open it with Ctrl+Enter to answer");
        });
    }

    #[test]
    fn with_no_agent_the_words_start_a_new_chat_in_the_project() {
        assert_eq!(default_target(&[], &[], Some("alpha")), Target::NewChat { project: Some("alpha".into()) });
        assert_eq!(default_target(&[], &[], None), Target::NewChat { project: None });
    }

    #[test]
    fn agents_that_were_never_used_are_not_the_default_while_none_waits() {
        let agents = [agent(1, "Claude", Look::Working, 5), agent(2, "Codex", Look::Idle, 90)];
        assert_eq!(default_target(&agents, &[], Some("alpha")), Target::NewChat { project: Some("alpha".into()) });
    }

    #[test]
    fn the_agent_used_last_that_is_still_alive_is_the_default() {
        let agents = [agent(1, "Claude", Look::Working, 5), agent(2, "Codex", Look::Idle, 90)];
        assert_eq!(default_target(&agents, &[key_of(2), key_of(1)], None), plain(2, "Codex"));
        // The newest use is gone: the one before it is the last that is alive.
        assert_eq!(default_target(&agents, &[key_of(9), key_of(1), key_of(2)], None), plain(1, "Claude"));
        // Every use is gone: a new chat.
        assert_eq!(default_target(&agents, &[key_of(9)], None), Target::NewChat { project: None });
    }

    #[test]
    fn the_agent_that_has_waited_longest_for_an_answer_beats_the_one_used_last() {
        let agents = [
            agent(1, "Claude", Look::Working, 5),
            asking(2, "Codex", 40, "Run cargo test?", &["Yes", "No"], false),
            asking(3, "Omp", 300, "Which branch?", &[], true),
            asking(4, "Pi", 300, "Later?", &[], true),
        ];
        assert_eq!(
            default_target(&agents, &[key_of(1)], Some("alpha")),
            Target::Waiting { pane: key_of(3), name: "Omp".into(), place: Some("tab3".into()), ask: "Which branch?".into(), choices: vec![], words: true }
        );
    }

    #[test]
    fn a_waiting_agent_that_said_nothing_of_its_question_still_takes_words() {
        let agents = [agent(1, "Claude", Look::Waiting, 12)];
        assert_eq!(
            default_target(&agents, &[], None),
            Target::Waiting { pane: key_of(1), name: "Claude".into(), place: Some("tab1".into()), ask: "Needs you".into(), choices: vec![], words: true }
        );
    }

    #[test]
    fn the_list_has_three_groups_and_each_is_in_its_order() {
        let agents = [
            agent(1, "Claude", Look::Working, 5),
            asking(2, "Codex", 40, "Run cargo test?", &["Yes", "No"], false),
            agent(3, "Omp", Look::Idle, 700),
            asking(4, "Pi", 300, "Which branch?", &[], true),
            agent(5, "Cursor", Look::Done, 9),
        ];
        let shown = groups(&agents, &[key_of(5), key_of(1)], Some("alpha"));
        let names = |targets: &[Target]| targets.iter().map(Target::label).collect::<Vec<_>>();
        assert_eq!(names(&shown.waiting), ["Pi", "Codex"], "the longest wait first");
        assert_eq!(names(&shown.running), ["Cursor", "Claude", "Omp"], "newest use first, then as given");
        assert_eq!(names(&shown.fresh), ["New Thread in alpha", "New Task\u{2026}"]);
        assert_eq!(shown.rows().len(), 7);
        assert_eq!(shown.rows()[0].label(), "Pi");
        assert_eq!(shown.rows()[6], Target::NewTask);
    }

    #[test]
    fn without_a_project_the_new_chat_row_does_not_name_one() {
        let shown = groups(&[], &[], None);
        assert!(shown.waiting.is_empty() && shown.running.is_empty());
        assert_eq!(shown.fresh.iter().map(Target::label).collect::<Vec<_>>(), ["New Thread", "New Task\u{2026}"]);
    }

    #[test]
    fn a_target_says_what_the_chip_and_the_empty_field_show() {
        let waiting = default_target(&[asking(1, "Codex", 3, "Run it?", &["Yes"], false)], &[], None);
        assert_eq!((waiting.waits(), waiting.pane()), (true, Some(&key_of(1))));
        assert_eq!(waiting.placeholder(), "Reply to Codex\u{2026}");
        let idle = plain(2, "Omp");
        assert_eq!((idle.waits(), idle.place()), (false, Some("tab2")));
        // Thread has its capital (fix6_thread_capital).
        assert_eq!(idle.placeholder(), "Ask an agent, reply to an ask, or start a new Thread\u{2026}");
        let blank = Target::Agent { pane: key_of(3), name: "Pi".into(), place: Some(String::new()) };
        assert_eq!(blank.place(), None, "an empty place is no place");
        assert_eq!(Target::NewTask.pane(), None);
    }

    #[test]
    fn the_agents_used_are_remembered_newest_first_without_repeats_and_not_without_end() {
        let mut recent = Recent::default();
        for n in [1, 2, 3, 1] {
            recent.note(&key_of(n));
        }
        assert_eq!(recent.keys(), [key_of(1), key_of(3), key_of(2)]);
        for n in 10..60 {
            recent.note(&key_of(n));
        }
        assert_eq!(recent.keys().len(), 24);
        assert_eq!(recent.keys()[0], key_of(59));
    }

    #[test]
    fn a_draft_is_kept_when_the_bar_goes_and_gone_when_the_words_are_sent() {
        let mut draft = Draft::default();
        assert_eq!(draft.text(), "");
        draft.keep("fix the build\nthen the docs");
        assert_eq!(draft.text(), "fix the build\nthen the docs");
        draft.keep("  \n ");
        assert_eq!(draft.text(), "", "spaces are no draft");
        draft.keep("again");
        draft.sent();
        assert_eq!(draft.text(), "");
    }

    #[test]
    fn return_sends_in_the_background_and_command_return_sends_and_opens() {
        let (target, none) = (plain(1, "Claude"), Mods::default());
        assert_eq!(key("enter", none, false, false, &target), Act::Send { bring: false });
        assert_eq!(key("enter", Mods { cmd: true, ..none }, false, false, &target), Act::Send { bring: true });
        assert_eq!(key("enter", Mods { shift: true, ..none }, false, false, &target), Act::Newline);
    }

    #[test]
    fn tab_opens_the_list_and_in_the_list_the_keys_move_pick_and_close_it() {
        let (target, none) = (plain(1, "Claude"), Mods::default());
        assert_eq!(key("tab", none, true, false, &target), Act::OpenList);
        assert_eq!(key("tab", none, true, true, &target), Act::CloseList);
        assert_eq!(key("down", none, true, true, &target), Act::Move(1));
        assert_eq!(key("up", none, true, true, &target), Act::Move(-1));
        assert_eq!(key("enter", none, false, true, &target), Act::PickRow, "Return in the list picks, it sends nothing");
        assert_eq!(key("escape", none, false, true, &target), Act::CloseList, "the list goes first, the bar stays");
        // With the list shut the arrows are the field's.
        assert_eq!(key("down", none, false, false, &target), Act::Pass);
    }

    #[test]
    fn escape_closes_the_bar() {
        assert_eq!(key("escape", Mods::default(), false, false, &plain(1, "Claude")), Act::Close);
    }

    #[test]
    fn a_digit_picks_a_choice_of_a_waiting_ask_only_while_the_field_is_empty() {
        let none = Mods::default();
        let waiting = Target::Waiting {
            pane: key_of(1),
            name: "Codex".into(),
            place: None,
            ask: "Run it?".into(),
            choices: vec!["Yes".into(), "Always".into(), "No".into()],
            words: false,
        };
        assert_eq!(key("1", none, true, false, &waiting), Act::Choose(0));
        assert_eq!(key("3", none, true, false, &waiting), Act::Choose(2));
        assert_eq!(key("4", none, true, false, &waiting), Act::Pass, "there is no fourth choice");
        assert_eq!(key("0", none, true, false, &waiting), Act::Pass);
        assert_eq!(key("2", none, false, false, &waiting), Act::Pass, "words are being written: the digit is a character");
        assert_eq!(key("2", Mods { cmd: true, ..none }, true, false, &waiting), Act::Pass);
        assert_eq!(key("2", none, true, false, &plain(1, "Claude")), Act::Pass, "nothing waits");
        assert_eq!(key("2", none, true, true, &waiting), Act::Pass, "the list is open");
    }

    #[test]
    fn a_send_comes_to_what_the_target_takes() {
        let waiting = |words| Target::Waiting {
            pane: key_of(2),
            name: "Codex".into(),
            place: None,
            ask: "Run it?".into(),
            choices: vec!["Yes".into(), "No".into()],
            words,
        };
        assert_eq!(plan(&plain(1, "Claude"), "  fix it \n", false), Plan::Say { pane: key_of(1), text: "fix it".into() });
        assert_eq!(plan(&waiting(true), "main", false), Plan::Reply { pane: key_of(2), text: "main".into() });
        assert_eq!(plan(&Target::NewChat { project: None }, "hello", false), Plan::NewChat { text: "hello".into() });
        assert_eq!(plan(&Target::NewTask, "port it", false), Plan::NewTask { text: "port it".into() });
        assert_eq!(plan(&plain(1, "Claude"), " \n ", false), Plan::Nothing);
        assert_eq!(plan(&Target::NewTask, "", false), Plan::Nothing);
        match plan(&waiting(false), "use 2 spaces", false) {
            Plan::Refuse(why) => assert_eq!(why, "Codex asks to choose: press 1-2, or answer in Cursio"),
            other => panic!("words must not be typed over a menu: {other:?}"),
        }
    }

    #[test]
    fn the_field_grows_from_one_line_to_five_and_no_taller_than_120_points() {
        assert_eq!(field_height(0), 24.0);
        assert_eq!(field_height(1), 24.0);
        assert_eq!(field_height(2), 48.0);
        assert_eq!(field_height(5), 120.0);
        assert_eq!(field_height(40), 120.0);
    }

    #[test]
    fn the_bar_is_centred_on_the_screen_and_its_card_a_little_over_a_quarter_down() {
        let screen = Frame { x: 0.0, y: 0.0, w: 1440.0, h: 1000.0 };
        let height = window_height();
        let window = bar_frame(screen, height);
        assert_eq!((window.w, window.h), (WIDTH + 2.0 * MARGIN, height));
        assert_eq!(window.x, (1440.0 - window.w) / 2.0);
        // The card's top is 28% of 1000 = 280 points below the top of the screen (the system counts y upwards).
        let card_top_from_screen_top = 1000.0 - (window.y + window.h - MARGIN);
        assert!((card_top_from_screen_top - 280.0).abs() < 1e-9, "{card_top_from_screen_top}");
    }

    #[test]
    fn on_a_second_screen_the_bar_is_on_that_screen() {
        let screen = Frame { x: 1440.0, y: -180.0, w: 1920.0, h: 1080.0 };
        let window = bar_frame(screen, 400.0);
        assert_eq!(window.x, 1440.0 + (1920.0 - window.w) / 2.0);
        let card_top_from_screen_top = (screen.y + screen.h) - (window.y + window.h - MARGIN);
        assert!((card_top_from_screen_top - 0.28 * 1080.0).abs() < 1e-9);
    }

    #[test]
    fn words_answer_what_a_terminal_asks_for_in_text_and_never_what_a_chat_asks() {
        let choices = vec!["Yes".to_string(), "No".to_string()];
        assert!(words_answer(Kind::Chat, &choices, false, true), "the form of a chat that has a place to write takes words");
        assert!(!words_answer(Kind::Chat, &choices, false, false), "a permission of a chat is answered by its choices");
        assert!(!words_answer(Kind::Chat, &[], false, false), "and a chat that offers nothing to write in takes none");
        assert!(words_answer(Kind::Terminal, &[], false, false));
        assert!(words_answer(Kind::Terminal, &choices, true, false), "a menu that asks for text");
        assert!(words_answer(Kind::Terminal, &choices, false, true), "an ask that says it takes free text");
        assert!(!words_answer(Kind::Terminal, &choices, false, false), "a digit inside words would pick a choice");
    }

    #[test]
    fn a_chat_that_asks_without_choices_is_not_pasted_into() {
        let target =
            Target::Waiting { pane: key_of(1), name: "Claude".into(), place: None, ask: "Why?".into(), choices: vec![], words: false };
        match plan(&target, "because", false) {
            // Thread has its capital (fix6_thread_capital).
            Plan::Refuse(why) => assert!(why.contains("Claude") && why.contains("Thread"), "{why}"),
            other => panic!("words must not be pasted into a chat: {other:?}"),
        }
    }

    #[test]
    fn the_keyboard_goes_back_to_where_it_was_when_the_bar_goes() {
        // Cursio's window had it: it has it again, shown or not.
        assert_eq!(hands_back(true, true, false, false), Hands::Window);
        assert_eq!(hands_back(true, false, false, false), Hands::Window);
        // Cursio's window was away and the user was in another program: that program has it again.
        assert_eq!(hands_back(false, false, false, false), Hands::Front);
        // Cursio's window was in view but the user was elsewhere: the user stays there, nothing is taken.
        assert_eq!(hands_back(false, true, false, false), Hands::Nobody);
    }

    #[test]
    fn nobody_is_given_the_keyboard_when_cursio_comes_forward_or_when_it_is_a_script() {
        for (had, shown) in [(true, true), (true, false), (false, true), (false, false)] {
            assert_eq!(hands_back(had, shown, true, false), Hands::Nobody, "Command and Return: the window comes forward by itself");
            assert_eq!(hands_back(had, shown, false, true), Hands::Nobody, "a script has no keyboard to give");
            assert_eq!(hands_back(had, shown, true, true), Hands::Nobody);
        }
    }

    fn chip(path: &str) -> Chip {
        Chip { path: PathBuf::from(path), picture: false, size: 1 }
    }

    #[test]
    fn a_chip_is_a_file_and_never_a_folder_or_what_is_not_there() {
        let dir = std::env::temp_dir().join(format!("cursio-quick-chips-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (note, shot) = (dir.join("notes.txt"), dir.join("Shot.PNG"));
        std::fs::write(&note, "hello").unwrap();
        std::fs::write(&shot, [1u8, 2, 3]).unwrap();
        let chip = Chip::of(&note).unwrap();
        assert_eq!((chip.name().as_str(), chip.picture, chip.size), ("notes.txt", false, 5));
        assert!(Chip::of(&shot).unwrap().picture, "a picture is told by its ending, in either case");
        let folder = dir.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(Chip::of(&dir), Err(format!("{folder} is not a file: only files go with a message")));
        assert_eq!(Chip::of(&dir.join("gone.txt")), Err("gone.txt is not there".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_same_file_is_one_chip_a_cross_takes_one_off_and_there_is_a_most() {
        let mut chips = Chips::default();
        assert_eq!(chips.add(chip("/a/one.txt")), Added::New);
        assert_eq!(chips.add(chip("/a/two.png")), Added::New);
        assert_eq!(chips.add(chip("/a/one.txt")), Added::Again, "the same file twice is one chip");
        assert_eq!(chips.paths(), [PathBuf::from("/a/one.txt"), PathBuf::from("/a/two.png")]);
        assert!(chips.remove(0));
        assert!(!chips.remove(5), "there is no chip there");
        assert_eq!(chips.paths(), [PathBuf::from("/a/two.png")]);
        // Put back after it came off, it is a new chip, at the end.
        assert_eq!(chips.add(chip("/a/one.txt")), Added::New);
        assert_eq!(chips.paths(), [PathBuf::from("/a/two.png"), PathBuf::from("/a/one.txt")]);
        for n in 0..MOST_CHIPS {
            chips.add(chip(&format!("/b/{n}")));
        }
        assert_eq!(chips.len(), MOST_CHIPS);
        assert_eq!(chips.add(chip("/c/late")), Added::Full);
        assert_eq!(chips.add(chip("/a/one.txt")), Added::Again, "one that is on the bar is told so, full or not");
    }

    #[test]
    fn a_draft_keeps_its_files_with_its_words_and_loses_both_when_they_are_sent() {
        let mut draft = Draft::default();
        draft.keep("look at this");
        let mut chips = Chips::default();
        chips.add(chip("/a/one.txt"));
        draft.keep_chips(chips.clone());
        assert_eq!((draft.text(), draft.chips()), ("look at this", &chips));
        // A picture that came while the bar was away is on it when it is back.
        assert_eq!(draft.add_chip(chip("/p/point-1.png")), Added::New);
        assert_eq!(draft.chips().len(), 2);
        draft.sent();
        assert_eq!((draft.text(), draft.chips().len()), ("", 0));
    }

    #[test]
    fn files_go_with_a_chat_as_files_are_typed_to_the_rest_and_never_go_to_another_computer() {
        let png = Chip { picture: true, ..chip("/a/shot.png") };
        let txt = chip("/a/notes.txt");
        let mut chips = Chips::default();
        chips.add(txt.clone());
        chips.add(png.clone());
        let chat = |pictures| Lands::Chat { pictures };
        // No file: nothing to decide, and nothing to refuse, even for an agent that is far.
        assert_eq!(carry(Lands::Terminal, true, "Claude", &Chips::default()), Ok(Carry::default()));
        // A chat takes them as files, in the order they were put.
        assert_eq!(carry(chat(true), false, "Claude", &chips), Ok(Carry { attach: chips.paths(), typed: vec![] }));
        // One whose agent takes no pictures is given the picture's path in words, and the other file as a file.
        assert_eq!(
            carry(chat(false), false, "Claude", &chips),
            Ok(Carry { attach: vec![txt.path.clone()], typed: vec![png.path.clone()] })
        );
        // A program in a terminal, and the words of a task, are typed the paths.
        for lands in [Lands::Terminal, Lands::Words] {
            assert_eq!(carry(lands, false, "Codex", &chips), Ok(Carry { attach: vec![], typed: chips.paths() }));
        }
        // A chat takes no more than a message can hold; a path is as short as any.
        let mut heavy = Chips::default();
        heavy.add(Chip { size: crate::chat::MOST_FILE + 1, ..chip("/a/big.bin") });
        assert_eq!(carry(chat(true), false, "Claude", &heavy), Err("big.bin is larger than 50 MB: take it off to send".to_string()));
        assert!(carry(Lands::Terminal, false, "Codex", &heavy).is_ok());
        // An agent on another computer cannot read a file of this one, of whatever kind it is.
        let far = "Omp is on another computer, which cannot read a file from this one: take the files off to send".to_string();
        assert_eq!(carry(chat(true), true, "Omp", &chips), Err(far.clone()));
        assert_eq!(carry(Lands::Terminal, true, "Omp", &chips), Err(far));
    }

    #[test]
    fn the_paths_that_are_typed_follow_the_words_as_mentions() {
        let base = Path::new("/work/app");
        let paths = [PathBuf::from("/work/app/src/a.rs"), PathBuf::from("/tmp/My Shot.png")];
        assert_eq!(typed_words("  look \n", &paths, base), "look @src/a.rs @\"/tmp/My Shot.png\"");
        assert_eq!(typed_words("", &paths, base), "@src/a.rs @\"/tmp/My Shot.png\"", "files alone are the paths alone");
        assert_eq!(typed_words(" fix ", &[], base), "fix");
        // For a place that is not known, the whole path.
        assert_eq!(typed_words("see", &paths[..1], Path::new("")), "see @/work/app/src/a.rs");
    }

    #[test]
    fn files_alone_are_a_send_and_what_an_agent_asks_is_not_answered_with_one() {
        let asking = Target::Waiting {
            pane: key_of(2),
            name: "Codex".into(),
            place: None,
            ask: "Which?".into(),
            choices: vec![],
            words: true,
        };
        assert_eq!(plan(&plain(1, "Claude"), "", true), Plan::Say { pane: key_of(1), text: String::new() });
        assert_eq!(plan(&Target::NewChat { project: None }, "  ", true), Plan::NewChat { text: String::new() });
        assert_eq!(plan(&plain(1, "Claude"), "", false), Plan::Nothing);
        for words in ["main", ""] {
            assert!(matches!(plan(&asking, words, true), Plan::Refuse(why) if why.contains("takes words only")), "{words:?}");
        }
        assert_eq!(plan(&asking, "main", false), Plan::Reply { pane: key_of(2), text: "main".into() });
    }

    #[test]
    fn a_frame_of_the_bar_comes_back_to_it_as_a_chip_or_as_nothing() {
        let mut capture = Capture::default();
        assert_eq!(capture.framed(Framed::Cancelled), None, "a frame the bar did not ask for is not the bar's");
        assert!(capture.frame());
        assert!(!capture.frame(), "there is one frame at a time");
        let picture = PathBuf::from("/c/points/point-1.png");
        assert_eq!(capture.framed(Framed::Picture(picture.clone())), Some(Back { chip: Some(picture), note: None }));
        assert_eq!(capture.framed(Framed::Cancelled), None, "it came back once");
        // Cancelled: the bar comes back as it went, with nothing new on it.
        assert!(capture.frame());
        assert_eq!(capture.framed(Framed::Cancelled), Some(Back::default()));
        // Failed: it comes back with a line that says why.
        assert!(capture.frame());
        let failed = capture.framed(Framed::Failed("The picture could not be taken: x".into()));
        assert_eq!(failed, Some(Back { chip: None, note: Some("The picture could not be taken: x".into()) }));
        assert!(capture.frame(), "and a frame can be asked for again");
    }

    #[test]
    fn dictation_asked_by_the_bar_is_typed_in_its_field_until_the_microphone_closes() {
        let mut capture = Capture::default();
        assert!(!capture.words_go_to_bar(true), "nothing was asked of the bar: words go where the keyboard is");
        capture.dictate();
        assert!(capture.words_go_to_bar(true));
        assert!(!capture.words_go_to_bar(false), "the bar is away: the words go where the keyboard is");
        // The system is slow to open the microphone: the bar's ask is not over because it is not open yet.
        capture.listening(false);
        assert!(capture.words_go_to_bar(true));
        capture.listening(true);
        assert!(capture.words_go_to_bar(true));
        capture.listening(false);
        assert!(!capture.words_go_to_bar(true), "the microphone closed: it is off");
        // The bar goes away while it listens: the microphone is to be closed with it.
        capture.dictate();
        capture.listening(true);
        assert!(capture.bar_gone(true));
        assert!(!capture.words_go_to_bar(true));
        // A dictation that the key started is not the bar's, and the bar leaving does not end it.
        capture.listening(true);
        assert!(!capture.bar_gone(true));
    }

    #[test]
    fn dictated_words_are_set_off_from_what_was_typed_and_from_what_comes_next() {
        assert_eq!(dictated("", "fix it"), "fix it ");
        assert_eq!(dictated("please", "fix it"), " fix it ", "typed words with no space after them are not run into");
        assert_eq!(dictated("please ", "fix it"), "fix it ");
        assert_eq!(dictated("one\n", "two"), "two ", "a new line is a place to begin");
        assert_eq!(dictated("so far", "  fix it  "), " fix it ", "the recognizer's own spaces are not kept");
        assert_eq!(dictated("so far", "   "), "", "no words are no typing");
    }

    #[test]
    fn the_last_words_of_a_dictation_that_the_bar_ended_by_going_away_go_to_its_draft() {
        let mut capture = Capture::default();
        capture.dictate();
        capture.listening(true);
        assert!(!capture.words_go_to_draft(), "the bar is up: the words go to its field");
        assert!(capture.bar_gone(true));
        assert!(capture.words_go_to_draft(), "the bar left while it listened: what it had heard is still to come");
        capture.listening(false);
        assert!(capture.words_go_to_draft(), "the microphone closes before the last words are given");
        // Another dictation, which nobody asked of the bar, begins: its words are for the pane.
        capture.listening(true);
        assert!(!capture.words_go_to_draft());
        // A bar that goes away with nothing open, or with a dictation that the key began, leaves nothing to come.
        capture.dictate();
        assert!(!capture.bar_gone(false));
        assert!(!capture.words_go_to_draft());
        assert!(!capture.bar_gone(true));
        assert!(!capture.words_go_to_draft());
        // The bar asks again before the last words came: they are the new dictation's.
        capture.dictate();
        capture.listening(true);
        assert!(capture.bar_gone(true));
        capture.dictate();
        assert!(!capture.words_go_to_draft());
    }

    #[test]
    fn what_is_dictated_after_the_bar_went_is_on_the_end_of_its_draft() {
        let mut draft = Draft::default();
        draft.keep("fix the parser");
        draft.dictate("and run the tests");
        assert_eq!(draft.text(), "fix the parser and run the tests ");
        draft.dictate("again");
        assert_eq!(draft.text(), "fix the parser and run the tests again ");
        let mut empty = Draft::default();
        empty.dictate("only this");
        assert_eq!(empty.text(), "only this ");
    }

    #[test]
    fn the_key_of_the_config_is_none_a_key_or_a_reason_and_a_refused_key_is_told_in_one_line() {
        assert_eq!(wanted_key(""), WantedKey::None);
        assert_eq!(wanted_key("   "), WantedKey::None, "spaces are no key");
        // Mended to the NEW fact (b1929): a PC has no Quick Entry key at the start, so what is read here is the key that the switch of the Shortcuts page sets (`config::QUICK_KEY`).
        let default = wanted_key(crate::config::QUICK_KEY);
        assert_eq!(default, WantedKey::Key(Hotkey { code: 0x0C, modifiers: hotkey::CTRL | hotkey::ALT }));
        assert_eq!(wanted_key("opt-space"), WantedKey::Key(Hotkey { code: 0x31, modifiers: hotkey::ALT }));
        assert!(matches!(wanted_key("w"), WantedKey::Invalid(why) if why.contains("ordinary typing")));
        // Nothing to tell for no key; the others say what the key was and what the system answered.
        assert_eq!(key_problem(&WantedKey::None, "x"), None);
        assert_eq!(
            key_problem(&default, "another program already uses that shortcut").as_deref(),
            Some("Quick Entry: ⌃⌥Q is not available: another program already uses that shortcut")
        );
        assert_eq!(
            key_problem(&wanted_key("w"), "").as_deref(),
            Some("Quick Entry: the shortcut in the settings is not valid: `w` would take ordinary typing from every program; add ctrl or cmd")
        );
    }

    #[test]
    fn a_window_that_would_end_below_the_screen_is_moved_up_into_it() {
        let screen = Frame { x: 0.0, y: 0.0, w: 1280.0, h: 600.0 };
        let window = bar_frame(screen, 500.0);
        assert_eq!(window.y, 0.0, "the bottom of the window is the bottom of the screen");
        assert_eq!(window.h, 500.0);
        // Mended to the new fact (the window is held to the screen): a window taller than the screen is as tall as the screen and stands on it, so nothing of it is out of sight; what gives way is
        // the list inside it, which scrolls.
        let tall = bar_frame(screen, 700.0);
        assert_eq!((tall.y, tall.h), (0.0, 600.0));
    }

    /// The scale of this test's thread goes back to a hundred whatever happens in the test.
    struct Whole;

    impl Drop for Whole {
        fn drop(&mut self) {
            crate::scale::set(crate::config::UiScale(crate::config::UiScale::WHOLE), crate::config::Density::Comfortable);
        }
    }

    /// A laptop screen of 768 points at the larger scales of the interface (845 points of window at 125 per cent, 946 at the most that the setting allows, 140), and a screen of 768 pixels that the system
    /// shows at 125 and at 150 per cent (614 and 512 points, with a window of 676 at a hundred): the bar's window is taller than the screen, and the foot of what stood in it was under the screen's edge. The
    /// window that the shell makes stands inside the screen.
    #[test]
    fn a_window_taller_than_a_short_screen_is_held_to_it_at_every_scale_and_screen() {
        let _whole = Whole;
        for (percent, tall) in [(125, 768.0), (crate::config::UiScale::MOST, 768.0), (crate::config::UiScale::WHOLE, 614.0), (crate::config::UiScale::WHOLE, 512.0)] {
            crate::scale::set(crate::config::UiScale(percent), crate::config::Density::Comfortable);
            let screen = Frame { x: 0.0, y: 0.0, w: 1366.0, h: tall };
            let window = bar_frame(screen, window_height());
            assert!(window.h <= screen.h, "at {percent} per cent the window is {} points tall on a screen of {}", window.h, screen.h);
            assert!(window.y >= screen.y && window.y + window.h <= screen.y + screen.h, "at {percent} per cent the window stands from {} to {} on a screen of {}", window.y, window.y + window.h, screen.h);
        }
    }
}

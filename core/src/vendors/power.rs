//! What an agent may do without the person's yes, as the START WORDS of its line say it, and the one rule that follows: a helper never starts
//! with more power than its Manager (the owner's `orch_power` A of 2026-10-24: "a helper gets no more power than its Manager"). The rule only
//! REFUSES, with words; it never changes what a helper is given and never lowers it.
//!
//! The facts are in the cards (`VendorSpec::power`): for each agent, the words of a start line that raise it (`--dangerously-skip-permissions`)
//! and what it is at least. A card that has no fact says `Unknown` (`NO_POWER`), as `NO_QUIRKS` says nothing of an agent's wording; a level
//! that is unknown, on either side, is never refused. This file reads a line against the cards and decides; the server asks it at the one
//! place every door of a CLI start ends (`server_power.rs`), and the command line asks it first where the server cannot (`--machine`) or must
//! not be late (`worktree new` makes a folder before it starts the agent).
//!
//! What a line ASKS FOR is what its words say and nothing else: a plain start asks for nothing, whatever the agent does by itself when it is
//! started plain (Codex edits in its workspace, pi has no approval step). A cap that refused those would refuse every plain start of them.
//! The one exception is an agent whose card says what a start that names NO mode begins in (`PowerTable::bare`): Claude Code began in its
//! `default` mode, which asks, until the adapter 0.101.0 and Claude Code 2.1.283, and begins in `auto`, which changes files without asking,
//! since. A plain start of it asks for that, and a word that names a mode (`--permission-mode`, `--settings`, `cursio acp --mode`) takes its place.

use super::{VendorId, VendorSpec, by_binary};
use crate::acp::{Approve, walk_options};

/// How much an agent may do without asking the person. `Unknown` is not a step of the ladder: it is what is said where our code knows
/// nothing, and it is never refused, on either side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Unknown,
    /// Plan, read only, or every action asks: a permission ask goes to the person, and an agent cannot allow it (`Server::gate_input`).
    Safe,
    /// Files change without asking; commands still ask.
    Edits,
    /// Nothing asks, or the sandbox is off.
    Full,
}

impl Level {
    /// The place on the ladder, none for `Unknown`.
    fn rank(self) -> Option<u8> {
        match self {
            Level::Unknown => None,
            Level::Safe => Some(0),
            Level::Edits => Some(1),
            Level::Full => Some(2),
        }
    }

    /// Whether this level is known to be higher than `other`. Where either is unknown it is not: nothing is refused for what is not known.
    pub fn above(self, other: Level) -> bool {
        matches!((self.rank(), other.rank()), (Some(this), Some(that)) if this > that)
    }

    /// The higher of two levels; an unknown one gives way to a known one.
    pub fn join(self, other: Level) -> Level {
        match (self.rank(), other.rank()) {
            (None, _) => other,
            (_, None) => self,
            (Some(this), Some(that)) if this >= that => self,
            _ => other,
        }
    }

    /// What a helper is said to have asked for, as the end of "it asked ...": `for full access`.
    pub fn asked_words(self) -> &'static str {
        match self {
            Level::Full => "for full access",
            Level::Edits => "to change files without asking",
            Level::Safe | Level::Unknown => "for nothing more",
        }
    }
}

/// One word of a start line that raises an agent, with where our code says what it means. `flags` are the spellings of one option (`-s` and
/// `--sandbox`); `value` is the word the option has to be given for this to hold (`danger-full-access`), or none for a flag that stands alone.
/// Only whole words count: `--model full-auto` is a model and not the flag, and a prompt that quotes the flag is one long word.
///
/// Since b191 a word can also be NAMED and raise nothing (`level: Safe`): a flag, or a value of one, that looks as if it raised the agent and
/// does not, or whose help does not say how wide it is. It changes no reading (nothing is lower than `Safe`, so the highest word is the same
/// with or without it); it is there so that the reason is written where the next reader of the card looks, and a test reads each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerWord {
    pub flags: &'static [&'static str],
    pub value: Option<&'static str>,
    /// What the word raises the agent to: `Edits` or `Full`; `Safe` for a word that is named and raises nothing (a word never lowers: what
    /// lowers an agent asks nothing of a cap, and is not read).
    pub level: Level,
    /// Where our code, or the agent's own `--help` as it was read on a day that is named, says it, in plain words: the owner reads the table of
    /// levels from this. A word at `Safe` begins with `not raised:` and says why.
    pub why: &'static str,
}

impl PowerWord {
    /// Whether the words after an agent's program give this option. A value is the next word (`-s danger-full-access`), or follows an `=`
    /// (`--sandbox=danger-full-access`), or, for a short option, is attached (`-sdanger-full-access`). What the word has to say to be the
    /// value is `says`.
    fn is_given(&self, rest: &[String]) -> bool {
        rest.iter().enumerate().any(|(at, given)| {
            self.flags.iter().any(|flag| match self.value {
                None => given == flag,
                Some(value) => {
                    (given == flag && rest.get(at + 1).is_some_and(|next| says(next, value)))
                        || given.strip_prefix(flag).and_then(|tail| tail.strip_prefix('=')).is_some_and(|tail| says(tail, value))
                        || (!flag.starts_with("--") && given.strip_prefix(flag).is_some_and(|tail| says(tail, value)))
                }
            })
        })
    }
}

/// Whether the word that an option was given says `value` (fix127, r5). A value that is a plain word (`danger-full-access`) is said by that word
/// whole. A value that is a SETTING, `key=wanted` (`sandbox_mode=danger-full-access`, `permissions.defaultMode=bypassPermissions`), is said by any word
/// that sets the key to the value the way the agent reads such a word, and not only by the one spelling that the card names:
/// - a `key = value` override, as Codex's `-c` reads it: its reader cuts at the first `=`, trims both sides and takes the quotes off the value, so
///   `sandbox_mode = "danger-full-access"` (spaces round the `=`, quotes round the value, as one word: `-c 'sandbox_mode = "danger-full-access"'`)
///   is the override that `sandbox_mode=danger-full-access` is. A space BEFORE the key is not read: the one word `-c sandbox_mode=x` (d2 pinned it
///   as a prompt and not as the option) is left as it was pinned;
/// - a JSON object that holds the key, nested by the dots of its name, as Claude's `--settings '{"permissions":{"defaultMode":"bypassPermissions"}}'`.
///
/// A word that is neither (a file's name, JSON that does not parse, a key that is not there or is not a string, a value that is another) says nothing,
/// and an option whose word is not read asks nothing, as before: nothing is refused for what is not understood. Nothing is opened here (a `--settings`
/// that names a file is such a word): the reading is of the words of the line and touches no disk.
pub(super) fn says(word: &str, value: &str) -> bool {
    if word == value {
        return true;
    }
    let Some((key, wanted)) = value.split_once('=') else {
        return false;
    };
    if word.trim_start().starts_with('{') { json_sets(word, key, wanted) } else { override_sets(word, key, wanted) }
}

/// Whether the word is a `key = value` override of `key` to `wanted`: the key ends at the first `=`, spaces round the `=` are no part of the key or
/// the value, and the quotes round the value (`"` or `'`) are not either, which is what Codex's own reader does with a `-c` word.
fn override_sets(word: &str, key: &str, wanted: &str) -> bool {
    let Some((name, value)) = word.split_once('=') else {
        return false;
    };
    name.trim_end() == key && value.trim().trim_matches(['"', '\'']) == wanted
}

/// Whether the word is a JSON object in which `key` (nested by its dots) is the string `wanted`.
fn json_sets(word: &str, key: &str, wanted: &str) -> bool {
    let Ok(object) = serde_json::from_str::<serde_json::Value>(word) else {
        return false;
    };
    let mut at = &object;
    for part in key.split('.') {
        match at.get(part) {
            Some(inner) => at = inner,
            None => return false,
        }
    }
    at.as_str() == Some(wanted)
}

/// One mode of an agent's Thread and what the agent may do without asking while it is in it (build76, backlog b198, the owner's answer "Да: по
/// текущему режиму, а где он неизвестен, по словам запуска"). `id` is the value of the agent's `mode` setting as the agent writes it
/// (`acceptEdits`): the Thread tells its window which one is current (`chat::Event::Settings`), and the server keeps it for a Manager
/// (`server_power.rs`). A person who switches the mode changes what the Manager may do, and the start words do not say it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModePower {
    pub id: &'static str,
    /// What the agent's own menu calls it, in lower case and without the word `mode`, for the words of a refusal: `plan`, `accept edits`.
    pub name: &'static str,
    /// What the agent may do in this mode: `Safe`, `Edits` or `Full`. `Unknown` for a mode that is NAMED and says nothing of whether the agent
    /// asks first (Cursor Agent's `agent`, OpenCode's `build`): no row decides then, and the start words do.
    pub level: Level,
    /// The agent's own words for the mode and where they are read (the fixture of its frame in `chat_options.rs`, or the agent's own source), in
    /// plain words: the owner reads the table of modes from this. A row at `Unknown` begins `no statement: ` and says why.
    pub why: &'static str,
}

/// What a card knows of the power of its agent's start words, and of its modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerTable {
    /// What the agent is at least, whatever words it is given and whatever mode the person picks later: `Safe` where it asks, `Full` for pi,
    /// which has no approval step at all. `Unknown` where our code says nothing.
    pub floor: Level,
    pub words: &'static [PowerWord],
    /// What each mode of the agent's Thread means (build76). Where a Thread is in a mode that has a row here with a known level, the row says
    /// what the agent may do NOW and the start words do not (`reading_of`); a mode that no row names is unknown and is never guessed. None for
    /// an agent whose frames carry no mode that says anything of power.
    pub mode_power: &'static [ModePower],
    /// What a start that names NO mode begins in, for an agent that chooses its own mode when it is told none (`Bare`). None for every agent whose
    /// plain start asks for nothing, which is every agent but Claude Code since the adapter 0.101.0.
    pub bare: Option<Bare>,
    /// The ids of the modes of `mode_power` that only the agent's own screen takes: its Thread's `session/new` lists none of them, so a Thread that is asked to begin in one ends at its
    /// start with the list of the modes it does offer. The row stays, because a start line that names the mode is read by it (`agy --mode auto`), and the page of settings keeps the mode in
    /// its menu and says that it is for the terminal (`agent_page::starts`). Empty for every agent whose Thread lists the modes of its card.
    pub terminal_only: &'static [&'static str],
}

impl PowerTable {
    /// Whether the card says anything of this agent's power.
    pub fn is_known(&self) -> bool {
        self.floor != Level::Unknown || !self.words.is_empty()
    }

    /// Whether the mode `id` is one that only the agent's own screen takes (`terminal_only`). The id is compared whole and with its case, as every id of the card is.
    pub fn is_terminal_only(&self, id: &str) -> bool {
        self.terminal_only.contains(&id)
    }
}

/// What a start with NO word of a mode begins in, for an agent that picks the mode itself when it is told none (build224). Claude Code began in its
/// `default` mode, which asks before it changes a file, and since the adapter 0.101.0 and Claude Code 2.1.283 it begins in `auto` unless its settings
/// or the words name another: a plain start of it changes files without asking. A cap that read it as a start at the floor let a helper begin in auto
/// under a Manager that must ask. The words of a line cannot say which mode the person's settings name (nothing is opened here), so a start that
/// names none is read at the level of the mode the agent begins in, and a start that names one is read by that word alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bare {
    /// The id of the mode that a start that names none begins in, as the agent's Thread says its modes (`ModePower::id`): the Thread's bar does not
    /// tell that mode as news (`chat_options::footer`), for it is where the session began.
    pub mode: &'static str,
    /// What the agent may do in that mode: the level of its row in `mode_power`, which a test holds to.
    pub level: Level,
    /// The flags whose words name the mode of a start (`--permission-mode`, `--dangerously-skip-permissions`, `--settings` with the key of the mode):
    /// a start that gives a row of the card with one of these begins in the mode that row says, and `level` is not its reading.
    pub mode_flags: &'static [&'static str],
    /// What a refusal caused by this reading tells to do instead, in plain words (`with_way_out`).
    pub way_out: &'static str,
    /// Where our code, or the agent's own source as it was read on a day that is named, says it.
    pub why: &'static str,
}

impl Bare {
    /// Whether this word of the card names the mode of a start.
    pub fn is_named_by(&self, word: &PowerWord) -> bool {
        word.flags.iter().any(|flag| self.mode_flags.contains(flag))
    }
}

/// The card of an agent of which our code says nothing, so that every start of it is `Unknown` and is never refused. Every card of an agent has a table now (the last one that said nothing,
/// Hermes Agent's, was read on 2026-11-21), so only a test build holds this: the card of the tests and the tests that ask what a card that says nothing means. A card of a new agent that has
/// read nothing yet takes the `cfg(test)` off and uses it again.
#[cfg(any(test, test_support))]
pub const NO_POWER: PowerTable = PowerTable { floor: Level::Unknown, words: &[], mode_power: &[], bare: None, terminal_only: &[] };

/// The row of a card for the mode that a Thread says it is in; none for a mode that no row names. The id is compared whole and with its case
/// (it is a word of the agent, and a near one is not it), and it is only compared, never read.
pub fn mode_row(card: &VendorSpec, id: &str) -> Option<&'static ModePower> {
    card.power.mode_power.iter().find(|row| row.id == id)
}

/// What a card says the agent may do in the mode `id`: the level of its row, `Unknown` where no row names the mode (never guessed). Only the tests
/// of the table ask it: `reading_of` takes the row itself, because it also says which row decided (a tree must build with no warning of its own, so
/// a lookup that no code of the program uses is a test's).
#[cfg(any(test, test_support))]
pub fn mode_level(card: &VendorSpec, id: &str) -> Level {
    mode_row(card, id).map_or(Level::Unknown, |row| row.level)
}

/// What the words after an agent's program ask for: the highest word of its card that is given, `Safe` when none is, `Unknown` for a card
/// that says nothing. A card that has a `bare` start reads a start that names no mode at that mode's level: `named` says that a mode was named
/// outside the words (by `cursio acp --mode`), and the second answer says that it was the silence of the start that raised the first (what a
/// refusal tells the way out of, `with_way_out`).
fn asked_in(rest: &[String], table: &PowerTable, named: bool) -> (Level, bool) {
    if !table.is_known() {
        return (Level::Unknown, false);
    }
    let given: Vec<&PowerWord> = table.words.iter().filter(|word| word.is_given(rest)).collect();
    let by_words = given.iter().map(|word| word.level).fold(Level::Safe, Level::join);
    match table.bare {
        Some(bare) if !named && !given.iter().any(|word| bare.is_named_by(word)) => (by_words.join(bare.level), bare.level.above(by_words)),
        _ => (by_words, false),
    }
}

/// What a Manager may do NOW (build76), and the row of its mode when that is what decided it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub level: Level,
    /// The mode that decided `level`: the row of the card for the mode the Manager is in, when it has one that says a level. None when the start words
    /// did, and for a Manager whose mode is not heard, not named by its card, or named with no statement.
    pub by_mode: Option<&'static ModePower>,
}

/// The level of an agent started with `words` (its own words, with or without its program in front): what its card says it is at least,
/// raised by any of the card's words that is given, or by the mode it begins in where the words name none (`PowerTable::bare`). `Unknown` for a
/// card that says nothing. The server reads a start through `spell`, which also says whether the silence of the start raised the level; this is the
/// level alone, for the tests that read one card's words.
#[cfg(any(test, test_support))]
pub fn power_of(words: &[String], card: &VendorSpec) -> Level {
    card.power.floor.join(asked_in(words, &card.power, false).0)
}

// ---- reading a line -----------------------------------------------------------------------------------------------------------------------

/// What a reading of a line is bounded by (b2681). A start line is written by an agent, so the bounds keep it from making the server spend time, and they are also the places behind
/// which a start can stand unread. A reading says when one of them left part of the line unread (`Budget::cut`): the end of a line past `LINE`, a command past `COMMANDS`, a word past
/// `HELD` or `WORDS`, a seventeenth agent or script, a script past `DEPTH`, and what is left when `TEXT` or `KEPT` is spent. A cut line that names an agent anywhere asks for `Full`
/// (`unread_asks_all`), for what stands in the part that is not read is not known and the rule is that a helper never starts with more power than its Manager: it is refused as a start of
/// full access is, in the same words. A cut line that names no agent asks for nothing that is known, as a line that is read to its end and names none does, and a line that is read to its
/// end is never taken for a cut one, whatever it names. So the bounds are wider than any line that is written to be run, and what a reading spends is bounded in all (`Budget`) and not
/// only along each bound, so that a line made of the worst of each costs no more than the worst of one. Before b2681 they were 4, 64, 512, 64 KiB and 8, and sixty-five commands that do
/// nothing, a ninth agent or 64 KiB of blanks hid `claude --dangerously-skip-permissions` from the cap; before this one, a start that was still behind the bounds asked for nothing that
/// is known, and nothing refused it for being cut.
///
/// What the worst line costs (`power_bounds_tests.rs`, the thread's CPU time in the test build, which is opt-level 0 and several times slower than the app's): 114 ms for 30 commands of
/// 900 agents each, 21 ms for 80 commands that name a shell 900 times each, and 11 ms or less for each of the others (`eval` and `-c` over and over, 120,000 commands, 120,000 words, one word of 5 MB,
/// a script wrapped seven deep with eight shell names at each level, a line wrapped ten deep). The old reader took 1.2 s at the test build for the shell names alone at the old bounds, for it looked
/// at each word after a shell name for its script and copied each in lower case. Those figures are of the reading alone: a line that is cut is scanned once more for the name of an agent
/// (`names_an_agent`), which asks the cards for at most `SCAN_WORDS` words and costs about 30 ms at the test build, so each of the others that is cut costs that much more, and the worst of them,
/// which is not cut, costs what it did; `power_cut_tests.rs` times the scan on the lines where it costs most. The app's build is several times faster than the test build, so the worst of them is a good deal under
/// the 50 ms that was asked of it (the app's own build was not timed here); the test holds the quickest of five readings of each line to 600 ms (it was one reading and 400 ms until 2026-11-20, when
/// the gate's Mac, shared by the fleet, charged the line of agents 340 to 540 ms of CPU time for the same work).
///
/// `DEPTH` is how many levels of `sh -c '...'` and `eval` are read, `COMMANDS` how many commands are kept, `WORDS` how many words of one command are looked at (the agent is looked for
/// among them, and so is each option, and its own words are the `WORDS` after it), `LINE` how many characters of a line, and of each script, are cut into words, and `PROGRAMS` how many
/// agents, and how many scripts, one command is read for: a real line names one or two.
const DEPTH: usize = 8;
const COMMANDS: usize = 1024;
const WORDS: usize = 2048;
const LINE: usize = 256 * 1024;
const PROGRAMS: usize = 16;
/// What one reading may spend in all, over the line and every script that is read out of it: the characters that are cut into words (a script counts when it is made and again when it
/// is cut, so a line that hands the same text on many times over, as `eval eval eval ...` does, pays for each hand), and the words that are kept (an agent is read against the words
/// after it, so these are what the reading of agents costs).
const TEXT: usize = 2 * LINE;
const KEPT: usize = 16 * 1024;
/// The words of one command that are kept: the agent is looked for among the first `WORDS` and its options among the `WORDS` after it.
const HELD: usize = 2 * WORDS;
/// The bounds of the scan of a cut line for the name of an agent (`names_an_agent`), which is one pass and no reading: a line of more than `SCAN` bytes is not scanned and is read as if it
/// named an agent; a word of more than `NAME` bytes (with its quotes off) is no program's name and is not asked of the cards; and the words past `SCAN_WORDS`, twice what one reading keeps,
/// are not looked at (each of the others is asked of the cards, which is what the scan costs), and a line that has more is read as if it named an agent. Each is wider than any line that
/// is written to be run.
const SCAN: usize = 1 << 20;
const NAME: usize = 4096;
const SCAN_WORDS: usize = 2 * KEPT;
/// The ways a line hides its start that a shell of Windows has (`Names`, `decoded_script`, `spread`) are bounded as the rest are: a text puts at most `NAMES` names in variables and a name is at most
/// `NAME_LONGEST` bytes (a name that is put when that is spent is a bound that hid it, `Budget::cut`), and the scan follows a script that is given as base64 inside another at most `SCAN_DEPTH` deep (a
/// script that is deeper is read as if it named an agent; every level is a third of the size of the one above it, so no line goes so deep).
const NAMES: usize = 64;
const NAME_LONGEST: usize = 64;
const SCAN_DEPTH: usize = 32;

/// What is left of what one reading may spend (`TEXT`, `COMMANDS`, `KEPT`), and whether a bound has left anything of the line unread.
struct Budget {
    text: usize,
    commands: usize,
    words: usize,
    /// Whether a bound left part of the line, or of a script that it hands on, unread: the end of a text past what is cut into words, commands or words past what is kept, a script that is not
    /// handed on (past `DEPTH`, or the seventeenth of a command), and what is left when the budget is spent. Never cleared: it is the line that was cut and not the text that was being read.
    cut: bool,
}

impl Budget {
    /// A reading that begins with `held` commands already kept (`way_out_of` reads several lines into one list).
    fn new(held: usize) -> Budget {
        Budget { text: TEXT, commands: COMMANDS.saturating_sub(held), words: KEPT, cut: false }
    }

    /// Whether there is nothing left to read with.
    fn spent(&self) -> bool {
        self.text == 0 || self.commands == 0 || self.words == 0
    }
}

/// An agent of a card found in a command: what the words after it ask for, the level it is at (its card's floor, raised by them), and whose card
/// it is (the mode of a Manager is read in that card: `reading_of`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Found {
    asked: Level,
    level: Level,
    vendor: VendorId,
    /// Whether `asked` is above what the words say because the start names no mode (`PowerTable::bare`): a refusal then tells the way out.
    bare: bool,
}

/// What one command says: the agents of the cards it names (a `cursio acp` line names the adapter that runs behind its `--`), and whether
/// Cursio's own `--approve all` is in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Spelling {
    found: Vec<Found>,
    approve_all: bool,
    /// Whether a word of the command names an agent after `PROGRAMS` of them were read: the seventeenth is not read, and a line that has one is a cut line (`unread_asks_all`).
    cut: bool,
}

/// A word is an assignment of the shell (`FOO=1 claude`) when it has a name before its `=`.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| !name.is_empty() && name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_'))
        && !word.starts_with(|ch: char| ch.is_ascii_digit())
}

/// Whether a word is Cursio, by its name, by a path to it, as a pane's shell spells it (`"$CURSIO_BIN"`), or as the file of the program that
/// runs (b475): the one rule of `agents::acp_command_of`, so that a line that is a Thread's is read as a Thread's here too.
fn is_cursio(word: &str) -> bool {
    crate::agents::is_cursio(word)
}

/// The agent a word names: its program (`claude`, `/usr/local/bin/claude`) or the package an `npx` runs (`@anthropic-ai/claude-code@latest`).
pub(super) fn vendor_of(word: &str) -> Option<VendorId> {
    let word = match word.rfind('@') {
        Some(at) if at > 0 && !word[at..].contains('/') => &word[..at],
        _ => word,
    };
    by_binary(word)
}

/// Whether the options of a `cursio acp` (`walk_options`: what stands before its agent) say `--approve all`. The last `--approve` decides, as it does
/// in `cursio acp` (`acp/options.rs`); a word of the agent's is the agent's own.
fn approves_all(options: &[(&str, Option<&str>)]) -> bool {
    let last = options.iter().rfind(|(flag, _)| *flag == "--approve");
    last.and_then(|(_, value)| value.and_then(Approve::parse)) == Some(Approve::All)
}

/// The mode that `cursio acp` is asked to put its agent in (`--mode plan`, which a profile start carries: `profiles.rs`): the id after the last
/// `--mode` among its options (`walk_options`), as `cursio acp` itself reads it. None where there is none. The setting that holds a SIDE of a
/// Thread to reading (`--side mode=plan`, `chat_ui/side/line.rs`) names the mode in the same way, so that the line of a side is a start in plan mode
/// and not one in the mode that the agent begins in.
fn mode_asked<'a>(options: &[(&str, Option<&'a str>)]) -> Option<&'a str> {
    let mut mode = None;
    for (flag, value) in options {
        match *flag {
            "--mode" => mode = *value,
            "--side" => {
                if let Some(id) = value.and_then(|setting| setting.strip_prefix("mode=")) {
                    mode = Some(id);
                }
            }
            _ => {}
        }
    }
    mode
}

/// What the words of one command say about power.
fn spell(words: &[String]) -> Spelling {
    let mut spelling = Spelling::default();
    let words = &words[words.iter().take_while(|word| is_assignment(word)).count()..];
    // What stands between `cursio acp` and its agent is Cursio's own (`--name Codex`, `--cwd /work/claude`), and is no agent's program. Where the agent begins is where `cursio acp` itself
    // finds it (`walk_options`: after the `--` that is not the word of an option, or at the first word that is no option), and the words before that place are skipped.
    let mut own_until = 0;
    // The mode that a `cursio acp` is told to start in, and the first agent that follows it: the mode is that agent's, and it is read in ITS card.
    let mut mode_for: Option<(usize, &str)> = None;
    for (at, word) in words.iter().enumerate().take(WORDS) {
        if at < own_until {
            continue;
        }
        if is_cursio(word) && words.get(at + 1).map(String::as_str) == Some("acp") {
            let walked = walk_options(&words[at + 2..]);
            spelling.approve_all |= approves_all(&walked.own);
            if let Some(mode) = mode_asked(&walked.own) {
                mode_for = Some((spelling.found.len(), mode));
            }
            own_until = at + 2 + walked.agent_at;
            continue;
        }
        if spelling.found.len() >= PROGRAMS {
            // The seventeenth agent is not read, and that is a cut; once it is seen there is nothing more to find out, so the words after it are not asked of the cards.
            spelling.cut = spelling.cut || vendor_of(word).is_some();
        } else if let Some(vendor) = vendor_of(word) {
            let rest = &words[at + 1..];
            let rest = &rest[..rest.len().min(WORDS)];
            let card = vendor.spec();
            // A `cursio acp` that was told a mode (`--mode`, `--side mode=...`) names it for the first agent that follows: that agent does not begin in
            // the mode it begins in when it is told none. Only a mode that the card has a row for does: `cursio acp` asks the agent for the id word for
            // word, an id that the agent does not offer is not started in, and the session then begins where it begins when it is told none.
            let named = mode_for
                .is_some_and(|(first, mode)| first == spelling.found.len() && mode_row(card, mode).is_some_and(|row| row.level != Level::Unknown));
            let (asked, bare) = asked_in(rest, &card.power, named);
            spelling.found.push(Found { asked, level: card.power.floor.join(asked), vendor, bare });
        }
    }
    // A start in a mode asks for what the card says that mode lets the agent do, as its words do; a mode that the card does not name, or names with no
    // statement, asks for nothing that is known (never guessed, as for a Manager's own mode).
    if let Some((first, mode)) = mode_for
        && let Some(found) = spelling.found.get_mut(first)
        && let Some(row) = mode_row(found.vendor.spec(), mode).filter(|row| row.level != Level::Unknown)
    {
        found.asked = found.asked.join(row.level);
        found.level = found.level.join(row.level);
    }
    spelling
}

/// Whether the word that is being made ends where a bare operator of redirection comes: when it is text of its own (`claude` in `claude>/dev/tty`). A word that is only a file descriptor's number (`2>`) or
/// the characters of an operator (`>>`, `&>`) is the operator's own and goes on with it, so that `2>&1` and `&>file` stay whole words, as they always were.
fn ends_before_redirect(word: &str) -> bool {
    !word.is_empty() && !word.chars().all(|ch| ch.is_ascii_digit() || matches!(ch, '<' | '>' | '&'))
}

/// A line as the commands it holds, each as its words with the quotes taken off: the shell's own way to cut a line (`;`, `&&`, `||`, `|`, `&`,
/// a new line or a Return, and the brackets that hold `$( )`), so that `cd src && claude --flag` is two commands and a quoted prompt is one word. The `&` of a redirection is no end of a command: in
/// `2>&1`, `>&2`, `<&3` and `&>file` it stays in its word, so that what stands after it is still the command's own words, as it is after `> file`. A bare `<`, `>` or `&>` ends the word before it, as a shell reads it
/// (`claude>/dev/tty --flag` is `claude --flag` with its output sent to a file), and it begins the next word with what is glued after it (`ends_before_redirect`). What is read is bounded: the first `LINE`
/// characters, within what `budget` has left (which is charged for them), as many commands as it has left, and `HELD` words of each (the others are cut and not kept); where that leaves
/// anything of the line unread, `budget.cut` says so.
fn split_line(line: &str, budget: &mut Budget) -> Vec<Vec<String>> {
    let mut commands: Vec<Vec<String>> = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut open = false;
    // Whether the character before this one was a `>` or a `<` that stands bare, neither quoted nor escaped: the `&` that follows it is a redirection's (`>&2`).
    let mut redirect = false;
    let (end, read) = prefix_of(line, LINE.min(budget.text));
    budget.text -= read;
    budget.cut |= end < line.len();
    let limit = budget.commands;
    let mut chars = line[..end].chars().peekable();
    let end_word = |words: &mut Vec<String>, word: &mut String, open: &mut bool, cut: &mut bool| {
        if *open {
            if words.len() < HELD {
                words.push(std::mem::take(word));
            } else {
                word.clear();
                *cut = true;
            }
            *open = false;
        }
    };
    while let Some(ch) = chars.next() {
        if commands.len() >= limit {
            budget.cut = true;
            break;
        }
        let after_redirect = std::mem::take(&mut redirect);
        // A bare operator of redirection ends the word before it, as a shell reads it: `claude>/dev/tty --flag` is `claude --flag` with its output sent to a file, and the operator, with what is glued after it,
        // begins the next word. (A quoted or escaped one never gets here: those are read in their own arms.)
        if open && (matches!(ch, '<' | '>') || (ch == '&' && chars.peek() == Some(&'>'))) && ends_before_redirect(&word) {
            end_word(&mut words, &mut word, &mut open, &mut budget.cut);
        }
        match ch {
            '\'' => {
                open = true;
                for inner in chars.by_ref() {
                    if inner == '\'' {
                        break;
                    }
                    word.push(inner);
                }
            }
            '"' => {
                open = true;
                while let Some(inner) = chars.next() {
                    match inner {
                        '"' => break,
                        '\\' => match chars.peek().copied() {
                            Some(next @ ('"' | '\\' | '$' | '`')) => {
                                word.push(next);
                                chars.next();
                            }
                            _ => word.push('\\'),
                        },
                        _ => word.push(inner),
                    }
                }
            }
            '\\' => {
                open = true;
                match chars.next() {
                    // A backslash before the end of a line joins the next line to it, and a Return that comes with a new line (CR LF) is one end of a line.
                    Some('\r') => {
                        chars.next_if_eq(&'\n');
                    }
                    Some('\n') | None => {}
                    Some(next) => word.push(next),
                }
            }
            '#' if !open => {
                for inner in chars.by_ref() {
                    if matches!(inner, '\n' | '\r') {
                        break;
                    }
                }
                end_word(&mut words, &mut word, &mut open, &mut budget.cut);
                if !words.is_empty() {
                    commands.push(std::mem::take(&mut words));
                }
            }
            // `>&2` and `<&3`, and `&>file`: the `&` is a part of the redirection and no end of a command.
            '&' if after_redirect || chars.peek() == Some(&'>') => {
                open = true;
                word.push('&');
            }
            // A Return ends a line as a new line does (a terminal makes the one of the other: what is typed into a pane ends its line with a Return), so what follows it is a command of its own.
            '\n' | '\r' | ';' | '&' | '|' | '(' | ')' | '`' => {
                end_word(&mut words, &mut word, &mut open, &mut budget.cut);
                if !words.is_empty() {
                    commands.push(std::mem::take(&mut words));
                }
            }
            ch if ch.is_whitespace() => end_word(&mut words, &mut word, &mut open, &mut budget.cut),
            ch => {
                open = true;
                word.push(ch);
                redirect = matches!(ch, '>' | '<');
            }
        }
    }
    end_word(&mut words, &mut word, &mut open, &mut budget.cut);
    if !words.is_empty() && commands.len() < limit {
        commands.push(words);
    }
    commands
}

/// Where the first `most` characters of `line` end (a byte position, so that the text can be cut there) and how many characters that is: all of the line when it is shorter. One pass over
/// what is read, and none over what is not (a line is of any size).
fn prefix_of(line: &str, most: usize) -> (usize, usize) {
    match line.char_indices().nth(most) {
        Some((at, _)) => (at, most),
        None => (line.len(), line.chars().count()),
    }
}

/// Whether a word is the option that makes a shell run the next word as its script: `-c`, `-lc`, `-ic` of a Unix shell, `/c` and `/k` of cmd, and
/// `-Command` of PowerShell with the shorter spellings that it tells apart (`-c`, `-com`), in any case.
fn is_script_flag(word: &str) -> bool {
    // No copy of the word in lower case: this is asked of every word of a command that names a shell.
    let is_command = |name: &str| !name.is_empty() && name.len() <= "command".len() && "command".as_bytes()[..name.len()].eq_ignore_ascii_case(name.as_bytes());
    if word.eq_ignore_ascii_case("/c") || word.eq_ignore_ascii_case("/k") || word.strip_prefix('-').is_some_and(is_command) {
        return true;
    }
    word.len() > 1 && word.starts_with('-') && !word.starts_with("--") && word[1..].chars().all(|ch| ch.is_ascii_alphabetic()) && word.contains('c')
}

// ---- the names and the scripts that a line hides in the ways of Windows (b2682) --------------------------------------------------------------

/// The names that the commands of one text put in variables, by the name in lower case, with what each holds: `c=claude`, `export c=claude`, `set c=claude` (cmd), `$c = 'claude'`, `$c='claude'` and
/// `$env:c = 'claude'` (PowerShell). A use of a name after that (`$c`, `${c}`, `%c%`, `$env:c`) is read as what the name holds, so that `$c='claude'; & $c --flag` is a start of `claude --flag`, as it is when
/// it runs. A name that is used before it is put is not read as if it were put, a name that is put to what no reading can know (`$c = (Get-Date)`) holds nothing, and what a program makes of a name when it runs
/// (`'cla' + 'ude'`, a script of Python) is not read at all. A Unix shell tells `$C` from `$c` and PowerShell and cmd do not: the reading is the wider of the two. At most `NAMES` are held, and another
/// that is put is a bound that left part of the line unread (`Budget::cut`).
#[derive(Default)]
struct Names {
    held: Vec<(String, String)>,
}

impl Names {
    /// What `name` holds, in any case.
    fn get(&self, name: &str) -> Option<&str> {
        self.held.iter().find(|(held, _)| held.eq_ignore_ascii_case(name)).map(|(_, value)| value.as_str())
    }

    /// `name` holds `value` from here on, or nothing where the value is not read.
    fn put(&mut self, name: &str, value: Option<String>, budget: &mut Budget) {
        let at = self.held.iter().position(|(held, _)| held.eq_ignore_ascii_case(name));
        match (at, value) {
            (Some(at), Some(value)) => self.held[at].1 = value,
            (Some(at), None) => drop(self.held.remove(at)),
            (None, Some(value)) if self.held.len() < NAMES && name.len() <= NAME_LONGEST => self.held.push((name.to_ascii_lowercase(), value)),
            (None, Some(_)) => budget.cut = true,
            (None, None) => {}
        }
    }

    /// `value` with the names that it uses read as what they hold: the value of a name that is put from another (`b=$a`).
    fn filled(&self, value: &str, budget: &mut Budget) -> String {
        self.expand(value, budget).unwrap_or_else(|| value.to_string())
    }

    /// What the command puts in variables. It is read before the words of the command are filled in, so that the name that a command puts is not replaced by what it held; the answer is how many words at the
    /// head of the command are that putting and no use of a name (`export`, `set`, each `name=value`, the `$c` of PowerShell's `$c = ...`).
    fn learn(&mut self, words: &[String], budget: &mut Budget) -> usize {
        // A Unix shell and cmd: the words `name=value`, which `export`, `declare` and the `set` of cmd may stand before.
        let mut at = 0;
        if words.first().is_some_and(|word| is_declaring(word)) {
            at = 1;
            while words.get(at).is_some_and(|word| word.starts_with('-')) {
                at += 1;
            }
        }
        while let Some((name, value)) = words.get(at).filter(|word| is_assignment(word)).and_then(|word| word.split_once('=')) {
            let value = self.filled(value, budget);
            self.put(name, Some(value), budget);
            at += 1;
        }
        if at > 0 {
            return at;
        }
        // PowerShell: `$c = 'claude'`, `$c='claude'`, `$env:c = 'claude'`, `${c} = 'claude'`.
        let Some(first) = words.first().filter(|word| word.starts_with('$')) else {
            return 0;
        };
        let (target, value) = match first.split_once('=') {
            Some((target, value)) => (target, Some(value)),
            None if words.get(1).is_some_and(|sign| sign == "=") => (first.as_str(), words.get(2).map(String::as_str)),
            None => return 0,
        };
        let Some((name, _)) = reference_in(target).filter(|(_, taken)| *taken == target.len()) else {
            return 0;
        };
        let value = value.filter(|value| !value.is_empty()).map(|value| self.filled(value, budget));
        self.put(name, value, budget);
        1
    }

    /// The words of a command, from the word at `from`, with each use of a name that is held replaced by what the name holds; what that makes is charged to `budget` as the text of a script is. The answer is
    /// the places of the words that were replaced and now hold a blank (a name that holds several words, `c='claude --flag'`), which `spread` reads as the words that they are.
    fn fill(&self, words: &mut [String], from: usize, budget: &mut Budget) -> Vec<usize> {
        let mut spaced = Vec::new();
        if self.held.is_empty() {
            return spaced;
        }
        for (at, word) in words.iter_mut().enumerate().skip(from) {
            if let Some(filled) = self.expand(word, budget) {
                if filled.contains(char::is_whitespace) {
                    spaced.push(at);
                }
                *word = filled;
            }
        }
        spaced
    }

    /// `word` with each use of a name that is held replaced by what the name holds; none where there is none. What a use makes (at least one letter, so that a word of nothing but uses of a name that holds
    /// nothing is bounded too) is charged to the text that `budget` has left, and a use that comes when none is left stays as it is, which is a cut.
    fn expand(&self, word: &str, budget: &mut Budget) -> Option<String> {
        if self.held.is_empty() || !word.contains(['$', '%']) {
            return None;
        }
        let mut made: Option<String> = None;
        let (mut copied, mut at) = (0, 0);
        while at < word.len() {
            let Some((name, taken)) = (if matches!(word.as_bytes()[at], b'$' | b'%') { reference_in(&word[at..]) } else { None }) else {
                at += 1;
                continue;
            };
            if let Some(value) = self.get(name) {
                let cost = value.len().max(1);
                if budget.text < cost {
                    budget.cut = true;
                    break;
                }
                budget.text -= cost;
                let out = made.get_or_insert_with(String::new);
                out.push_str(&word[copied..at]);
                out.push_str(value);
                copied = at + taken;
            }
            at += taken;
        }
        made.map(|mut out| {
            out.push_str(&word[copied..]);
            out
        })
    }
}

/// Whether a word is what takes the words `name=value` after it and puts them in variables: `export`, `declare`, `local`, `readonly` and `typeset` of a Unix shell and the `set` of cmd, in any case.
fn is_declaring(word: &str) -> bool {
    ["export", "declare", "local", "readonly", "typeset", "set"].iter().any(|name| word.eq_ignore_ascii_case(name))
}

/// Whether `name` is the name of a variable that a use can say: letters, digits and the underscore, at most `NAME_LONGEST` of them.
fn is_variable(name: &str) -> bool {
    !name.is_empty() && name.len() <= NAME_LONGEST && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

/// `name` without the `env:` that stands before the name of a variable of the environment in PowerShell (`$env:c`).
fn without_env(name: &str) -> &str {
    match name.get(..4) {
        Some(head) if head.eq_ignore_ascii_case("env:") => &name[4..],
        _ => name,
    }
}

/// The name that the use of a variable at the start of `word` says, and how many bytes the use takes: `$c`, `${c}`, `$env:c`, `${env:c}` and `%c%`. None where the word does not start with one. A name is looked
/// for in at most `NAME_LONGEST` bytes, so that a word of nothing but openings costs no more than its length.
fn reference_in(word: &str) -> Option<(&str, usize)> {
    if let Some(rest) = word.strip_prefix("${") {
        let end = rest.bytes().take(NAME_LONGEST + 5).position(|byte| byte == b'}')?;
        let name = without_env(&rest[..end]);
        return is_variable(name).then_some((name, end + 3));
    }
    if let Some(rest) = word.strip_prefix('$') {
        let plain = without_env(rest);
        let end = plain.bytes().position(|byte| !(byte.is_ascii_alphanumeric() || byte == b'_')).unwrap_or(plain.len());
        let start = rest.len() - plain.len();
        return (end > 0 && end <= NAME_LONGEST).then_some((&plain[..end], 1 + start + end));
    }
    if let Some(rest) = word.strip_prefix('%') {
        let end = rest.bytes().take(NAME_LONGEST + 1).position(|byte| byte == b'%')?;
        return is_variable(&rest[..end]).then_some((&rest[..end], end + 2));
    }
    None
}

/// Whether a word is the option of PowerShell that is given a script as base64: `-EncodedCommand`, and the first letters of it that no other option has (`-e`, `-ec`, `-enc`), in any case.
fn is_encoded_flag(word: &str) -> bool {
    const FULL: &[u8] = b"encodedcommand";
    let Some(name) = word.strip_prefix(['-', '/']) else {
        return false;
    };
    !name.is_empty() && ((name.len() <= FULL.len() && FULL[..name.len()].eq_ignore_ascii_case(name.as_bytes())) || name.eq_ignore_ascii_case("ec"))
}

/// The script that PowerShell reads in the word that its option `-EncodedCommand` is given: standard base64 of the letters of the script as UTF-16, the low byte first, the `=` that fill it up at the end left
/// out or whole. None for a word that is not that, which is no script. One pass over the word, and what it makes is a third of its size.
fn decoded_script(blob: &str) -> Option<String> {
    let digits = blob.trim_end_matches('=');
    let padding = blob.len() - digits.len();
    if padding > 2 || digits.len() % 4 == 1 || (padding > 0 && !blob.len().is_multiple_of(4)) {
        return None;
    }
    let mut units: Vec<u16> = Vec::with_capacity(digits.len() * 3 / 8 + 1);
    let (mut held, mut bits, mut low) = (0u32, 0u32, None::<u8>);
    for digit in digits.bytes() {
        let value = match digit {
            b'A'..=b'Z' => digit - b'A',
            b'a'..=b'z' => digit - b'a' + 26,
            b'0'..=b'9' => digit - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        held = (held << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            let byte = (held >> bits) as u8;
            held &= (1 << bits) - 1;
            match low.take() {
                Some(first) => units.push(u16::from_le_bytes([first, byte])),
                None => low = Some(byte),
            }
        }
    }
    if low.is_some() || units.is_empty() {
        return None;
    }
    String::from_utf16(&units).ok()
}

/// Whether a word is the cmdlet of PowerShell that runs the text it is given as a script: `Invoke-Expression` and its alias `iex`, in any case.
fn is_invoke_expression(program: &str) -> bool {
    program.eq_ignore_ascii_case("iex") || program.eq_ignore_ascii_case("invoke-expression")
}

/// Whether a word is the option of `Start-Process` that is given the arguments of the program: `-ArgumentList`, its alias `-Args`, and the first letters of the name that no other option has (`-a`, `-arg`).
fn is_arguments_flag(word: &str) -> bool {
    const FULL: &[u8] = b"argumentlist";
    let Some(name) = word.strip_prefix('-') else {
        return false;
    };
    !name.is_empty() && ((name.len() <= FULL.len() && FULL[..name.len()].eq_ignore_ascii_case(name.as_bytes())) || name.eq_ignore_ascii_case("args"))
}

/// Where the arguments of a `Start-Process` (or its alias `saps`) stand: the word after its `-ArgumentList`. PowerShell takes it as the list of them, which is written `'--model','y'` or as one string, `"--model y"`.
fn arguments_of(words: &[String]) -> Option<usize> {
    if !words.iter().take(WORDS).any(|word| word.eq_ignore_ascii_case("start-process") || word.eq_ignore_ascii_case("saps")) {
        return None;
    }
    let at = words.iter().take(WORDS).position(|word| is_arguments_flag(word))? + 1;
    (at < words.len()).then_some(at)
}

/// The words of a command as `spell` is to read them where they are not the words as they stand: a use of a name that held several words is those words (`c='claude --flag'; $c`, which a shell cuts at the
/// blanks), and the arguments that `Start-Process` is given as one word are the words of the program that it starts (`-ArgumentList "--model y --flag"`, or the list `'--model','y'`). The words that are not those
/// stay as they were, so that a quoted prompt is still one word. None where there is nothing to spread. At most `HELD` words, and no more than `budget` has left to keep: the rest is a cut.
fn spread(words: &[String], spaced: &[usize], budget: &mut Budget) -> Option<Vec<String>> {
    let arguments = arguments_of(words).filter(|&at| words[at].contains(|ch: char| ch.is_whitespace() || ch == ','));
    if spaced.is_empty() && arguments.is_none() {
        return None;
    }
    let mut spaced = spaced.iter().copied().peekable();
    let mut spread: Vec<String> = Vec::with_capacity(words.len());
    for (at, word) in words.iter().enumerate() {
        let list = arguments == Some(at);
        if spaced.next_if_eq(&at).is_some() || list {
            spread.extend(word.split(|ch: char| ch.is_whitespace() || (list && ch == ',')).filter(|part| !part.is_empty()).map(str::to_string));
        } else {
            spread.push(word.clone());
        }
    }
    if spread.len() > HELD {
        spread.truncate(HELD);
        budget.cut = true;
    }
    let extra = spread.len().saturating_sub(words.len());
    if extra > budget.words {
        spread.truncate(words.len() + budget.words);
        budget.words = 0;
        budget.cut = true;
    } else {
        budget.words -= extra;
    }
    Some(spread)
}

/// The scripts that a command hands on as lines of their own, at most `most` of them (`PROGRAMS`, and none at the last level of `DEPTH`): the word after each option that makes a shell run it
/// (`-c`, `/c`, `-Command`), where a shell is named before the option, and the words after each `eval`, put together. Each word is looked at once, so that a command that names its shell a
/// thousand times costs no more than one that names it once, and the text of each script is charged to `budget`, which stops the making of scripts when it is spent. A script that is found
/// and is not made, for there are `most` of them already or the text is spent, is a script that is not read: `budget.cut` says so, and nothing more is looked for. The script that PowerShell is given as
/// base64 (`-EncodedCommand`) and the text that its `iex` and `Invoke-Expression` are given (`before` is the command in front of this one, which a pipe gives to an `iex` that has no text of its own) are
/// scripts too (b2682).
fn scripts_in(words: &[String], budget: &mut Budget, most: usize, before: Option<&[String]>) -> Vec<String> {
    let mut scripts: Vec<String> = Vec::new();
    let mut shell = false;
    for (at, word) in words.iter().enumerate().take(WORDS) {
        let program = crate::os_paths::last_part(word);
        // `powershell.exe` is the shell that `powershell` is. Every option that takes a script is read: a word that only looks like one
        // (`-ExecutionPolicy Bypass`) may stand before the real one (`-Command "..."`).
        if shell && is_script_flag(word) && let Some(script) = words.get(at + 1) {
            if scripts.len() >= most || budget.text == 0 {
                budget.cut = true;
                break;
            }
            budget.text = budget.text.saturating_sub(script.len());
            scripts.push(script.clone());
        }
        // The script that `-EncodedCommand` is given is base64 of its letters as UTF-16 (PowerShell): what it holds is a line of its own, read besides the word as it stands (`-ec` is also an option that a Unix
        // shell has with `-c` in it, which takes the next word for a script as it is).
        if shell && is_encoded_flag(word) && let Some(script) = words.get(at + 1).and_then(|blob| decoded_script(blob)) {
            if scripts.len() >= most || budget.text == 0 {
                budget.cut = true;
                break;
            }
            budget.text = budget.text.saturating_sub(script.len());
            scripts.push(script);
        }
        shell |= crate::procinfo::is_shell(super::without_program_extension(program));
        // The words after an `eval` are put together and are a line of its own, and so are the text that PowerShell's `iex` and `Invoke-Expression` are given and the text that is piped into one (the words of
        // the command before it: `'claude --flag' | iex`).
        let given = if program == "eval" {
            words.get(at + 1..).filter(|rest| !rest.is_empty())
        } else if is_invoke_expression(program) {
            words.get(at + 1..).filter(|rest| !rest.is_empty()).or(before)
        } else {
            None
        };
        if let Some(given) = given {
            if scripts.len() >= most || budget.text == 0 {
                budget.cut = true;
                break;
            }
            let script = given.iter().take(WORDS).map(String::as_str).collect::<Vec<_>>().join(" ");
            budget.text = budget.text.saturating_sub(script.len());
            scripts.push(script);
        }
    }
    scripts
}

/// Every command a line holds, also the ones inside `sh -c '...'` and `eval '...'`, which are lines of their own, added to `into`. The line is read breadth first: its own commands, then the
/// scripts that they hand on, then theirs, so that what is written at the top is read before anything below it can spend what the reading has (`Budget`). It says whether a bound left
/// anything unread: a line that was cut (`Budget::cut`), a command of more than `WORDS` words (the agent is looked for among the first, and its options among the next), and what is left
/// when the budget is spent, which is nothing where it is no more than blanks. A command is read with each name that the text put in a variable before it replaced by what the name holds (`Names`), and its
/// words are spread where one of them holds several or `Start-Process` is given its arguments as one (`spread`); what these cost is charged to the budget as the text of a script is (b2682).
fn commands_of(line: &str, into: &mut Vec<Vec<String>>) -> bool {
    let mut budget = Budget::new(into.len());
    let mut texts: Vec<std::borrow::Cow<str>> = vec![line.into()];
    for depth in 0..=DEPTH {
        let mut next: Vec<std::borrow::Cow<str>> = Vec::new();
        for (at, text) in texts.iter().enumerate() {
            if budget.spent() {
                return budget.cut || texts[at..].iter().chain(&next).any(|left| !left.trim().is_empty());
            }
            // What this text puts in variables, and where the command before the one that is read stands (the text that a pipe gives to an `iex`).
            let mut names = Names::default();
            let mut before: Option<usize> = None;
            for mut words in split_line(text, &mut budget) {
                if budget.words == 0 || budget.commands == 0 {
                    return true;
                }
                budget.cut |= words.len() > WORDS.min(budget.words);
                words.truncate(budget.words);
                budget.words -= words.len();
                budget.commands -= 1;
                // A name that the command puts is learned before its words are read, and each use of a name that was put before is read as what the name holds (b2682).
                let own = names.learn(&words, &mut budget);
                let spaced = names.fill(&mut words, own, &mut budget);
                // The scripts of the last level are handed on to no one: it is a cut where there is one.
                let most = if depth < DEPTH { PROGRAMS } else { 0 };
                let behind = before.map(|ix| &into[ix][..]);
                next.extend(scripts_in(&words, &mut budget, most, behind).into_iter().map(std::borrow::Cow::from));
                into.push(spread(&words, &spaced, &mut budget).unwrap_or(words));
                before = Some(into.len() - 1);
            }
        }
        if next.is_empty() {
            return budget.cut;
        }
        texts = next;
    }
    budget.cut
}

/// Every command a line holds, as a shell reads it: the Unix way (`commands_of`), and on Windows, where the shell of a pane is PowerShell or cmd, also
/// the way of those two. There a backslash is a part of a path and no escape (the Unix way drops it and joins the letters, so a path to an agent is no
/// agent's name), and a backtick (PowerShell) or a caret (cmd) only quotes the letter after it (the Unix way reads one as the end of a command, the other
/// as a letter), and a caret or a backtick at the end of a line joins it to the next (`continued`: `cla^` and a new line and `ude` is `claude`, which the Unix way reads as two words). A line asks
/// for what the higher of the two readings says, so that nothing that the first one finds is lost. The second answer says whether either reading left anything of the
/// line unread (`commands_of`).
fn commands_in(line: &str) -> (Vec<Vec<String>>, bool) {
    let mut commands = Vec::new();
    let mut cut = commands_of(line, &mut commands);
    if cfg!(windows) && line.contains(['\\', '`', '^']) {
        let head: String = line.chars().take(LINE).collect();
        let head = continued(&head, &JOINS_OF_WINDOWS).unwrap_or(head);
        let flat: String = head.chars().filter(|ch| !matches!(ch, '`' | '^')).map(|ch| if ch == '\\' { '/' } else { ch }).collect();
        cut |= commands_of(&flat, &mut commands);
    }
    (commands, cut)
}

/// What the part of a line that a bound left unread asks for: `Full` where the line names an agent anywhere (`names_an_agent`), for what stands in that part is not known and a helper never
/// starts with more power than its Manager; nothing that is known (`Unknown`) where it names none, and where no bound cut the reading, whatever the line names. The refusal of it has the words
/// of a start that asks for full access, as it always had: no sentence is made for a cut line.
fn unread_asks_all(cut: bool, line: &str) -> Level {
    if cut && names_an_agent(line) { Level::Full } else { Level::Unknown }
}

/// Whether a line names an agent anywhere, whether or not a reading reached the place: the scan for an agent that a bound hid. It reads no commands and runs no script: the line is cut into
/// words at the blanks and the characters that end a command (`; & | ( ) < >`), and each word is asked of the cards as the reader asks it (`vendor_of`: a program, a path to one, a
/// package that an `npx` runs). A quote or a backslash inside a word is dropped, so that `cla''ude` is `claude`, as a shell reads it, and a word is also read with its backslashes as the
/// parts of a path (`C:\Users\me\npm\claude.cmd`) and with its backticks and carets dropped, as a Windows shell reads it, so that the scan is the same on every system and finds what any of
/// the readings of the line could find. A word that a line continues (`cla\` and a new line and `ude`, which a Unix shell joins into `claude`, as cmd does with a caret and PowerShell with a backtick) is
/// one word to the readers, so the line is scanned once more as each of those shells joins it (`continued`): a name that is cut across two lines is the name that the reader reads, and
/// a line that decoys cut cannot hide it by that (a line is scanned as it is, and as each of the two joins of it, where it has a join). It is bounded in itself:
/// a line of more than `SCAN` bytes is not scanned and is read as if it named an agent, a word of more than `NAME` bytes is no program's name, and the words that are asked of the cards, in all the scans of
/// the line together, are at most `SCAN_WORDS` (a line that has more is read as if it named one), so that it costs the same for any line, a line that joins as much as one that does not.
/// The server asks it of a start line that a pane is given, to know whether the program in it is an agent's: a helper whose agent never says a word is owed to its Manager (`server_ends`).
pub fn names_an_agent(line: &str) -> bool {
    if line.len() > SCAN {
        return true;
    }
    let mut left = SCAN_WORDS;
    scan_words(line, &mut left, 0)
        || [&JOINS_OF_UNIX[..], &JOINS_OF_WINDOWS[..]].into_iter().any(|marks| continued(line, marks).is_some_and(|joined| scan_words(&joined, &mut left, 0)))
}

/// The scan of `names_an_agent` over one text: its words, each asked of the cards and counted off `left`, the words that the scans of the line may still look at; a word that comes when none is left is
/// taken for the name of an agent. What stands after the `=` of a word is asked as well (`c=claude`: the name that a use of the variable reads), and so is what a script that is given as base64 holds
/// (`-EncodedCommand` of PowerShell, which the reader reads as a line of its own): scanned as the text that it is, `depth` levels down at most (a script that is deeper is taken for the name of an agent). The
/// script is the word after the option, or after the sign of a variable that is put (`$s = '...'`) or the value of `name=value`, for a variable may hold it, and any word that comes after a variable has been
/// put to the option itself (`f=-enc; pwsh $f ...`), for the use of it may be anywhere (b2682).
fn scan_words(text: &str, left: &mut usize, depth: usize) -> bool {
    let ends = |ch: char| ch.is_whitespace() || matches!(ch, ';' | '&' | '|' | '(' | ')' | '<' | '>');
    let (mut after_flag, mut after_sign, mut flag_held) = (false, false, false);
    text.split(ends).filter(|word| !word.is_empty()).any(|word| {
        if *left == 0 {
            return true;
        }
        *left -= 1;
        let follows_flag = std::mem::replace(&mut after_flag, is_encoded_flag(word));
        let follows_sign = std::mem::replace(&mut after_sign, word == "=");
        flag_held |= follows_sign && is_encoded_flag(unquoted(word));
        if names_a_program(word) {
            return true;
        }
        let value = word.split_once('=').map(|(_, value)| value).filter(|value| !value.is_empty());
        if let Some(value) = value {
            if *left == 0 {
                return true;
            }
            *left -= 1;
            if names_a_program(value) {
                return true;
            }
            flag_held |= is_encoded_flag(unquoted(value));
        }
        let given = (follows_flag || follows_sign || flag_held).then_some(word);
        [given, value].into_iter().flatten().any(|blob| decoded_script(unquoted(blob)).is_some_and(|script| depth >= SCAN_DEPTH || scan_words(&script, left, depth + 1)))
    })
}

/// `word` without the quotes round it.
fn unquoted(word: &str) -> &str {
    word.trim_matches(['\'', '"'])
}

/// What ends a line that a Unix shell goes on with on the next: the backslash.
const JOINS_OF_UNIX: [char; 1] = ['\\'];
/// What ends a line that the shells of Windows go on with on the next: the caret of cmd and the backtick of PowerShell.
const JOINS_OF_WINDOWS: [char; 2] = ['^', '`'];

/// `text` as a shell reads it that joins a line to the next when the line ends in one of `marks`: the mark, a carriage return after it and the new line are gone, so that the words on the two
/// sides are one word. A mark that has one of its own kind before it is that one's (`\\` at the end of a line is a backslash, and joins nothing), as the readers have it. None where
/// nothing is joined. One pass, and a run of marks is counted once.
fn continued(text: &str, marks: &[char]) -> Option<String> {
    if !text.contains('\n') || !text.contains(marks) {
        return None;
    }
    let mut joined = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if !marks.contains(&ch) {
            joined.push(ch);
            continue;
        }
        let mut run = 1;
        while chars.next_if_eq(&ch).is_some() {
            run += 1;
        }
        let mut after = chars.clone();
        after.next_if_eq(&'\r');
        if run % 2 == 1 && after.next_if_eq(&'\n').is_some() {
            // The last mark of the run, the carriage return and the new line are the join.
            joined.extend(std::iter::repeat_n(ch, run - 1));
            chars = after;
        } else {
            joined.extend(std::iter::repeat_n(ch, run));
        }
    }
    (joined.len() != text.len()).then_some(joined)
}

/// Whether one word of a line is the name of an agent's program, read as a shell would read it, and as the shell of Windows would (`names_an_agent`).
fn names_a_program(word: &str) -> bool {
    let is_agent = |name: &str| name.len() <= NAME && vendor_of(name).is_some();
    let quoted = word.contains(['\'', '"']);
    let escaped = word.contains(['\\', '`', '^']);
    if !quoted && !escaped {
        return is_agent(word);
    }
    // As a Unix shell reads it: the quotes and the backslashes are taken off, and a backtick ends a command.
    let unix: String = word.chars().filter(|ch| !matches!(ch, '\'' | '"' | '\\')).collect();
    if unix.split('`').any(|name| !name.is_empty() && is_agent(name)) {
        return true;
    }
    // As the shell of Windows reads it: a backslash is a part of a path, and a backtick or a caret only quotes the letter after it. A word that has none of them reads the same.
    if !escaped {
        return false;
    }
    let flat: String = word.chars().filter(|ch| !matches!(ch, '\'' | '"' | '`' | '^')).map(|ch| if ch == '\\' { '/' } else { ch }).collect();
    is_agent(&flat)
}

/// What the words of a start line ask for, as the highest level among the agents it names and Cursio's `--approve all`. A line that names
/// no agent of a card, or only agents whose cards say nothing, asks for nothing that is known: `Unknown`. A plain start of a known agent is `Safe`,
/// except where the card says what a start that names no mode begins in (`PowerTable::bare`, Claude Code's `Edits`, build224). A line that a bound cut short and that names an agent
/// anywhere asks for `Full` (`unread_asks_all`), for what stands in the part that is not read is not known; one that names none asks for nothing that is known.
pub fn asked_by(line: &str) -> Level {
    let (commands, mut cut) = commands_in(line);
    let mut asked = Level::Unknown;
    for words in &commands {
        let spelled = spell(words);
        cut |= spelled.cut;
        if spelled.approve_all {
            asked = asked.join(Level::Full);
        }
        for found in spelled.found {
            asked = asked.join(found.asked);
        }
    }
    asked.join(unread_asks_all(cut, line))
}

/// What a start line lets its agent do once it runs, as the highest `level` among the agents it names and Cursio's `--approve all`: what each
/// card says the agent is at least (pi has no approval step, so a plain `pi` is `Full` here and asks for nothing in `asked_by`), raised by the
/// words of the line. `Unknown` for a line that names no agent of a card, or only agents whose cards say nothing. It is what decides whether a
/// helper may change files without asking, and so whether it is given a Worktree of its own (`helper_worktree.rs`); no cap reads it. A line that a bound cut short and that names an agent
/// anywhere is `Full` here too (`unread_asks_all`): what stands in the part that is not read may change files, and a helper that may is given a Worktree.
pub fn level_by(line: &str) -> Level {
    let (commands, mut cut) = commands_in(line);
    let mut level = Level::Unknown;
    for words in &commands {
        let spelled = spell(words);
        cut |= spelled.cut;
        if spelled.approve_all {
            level = level.join(Level::Full);
        }
        for found in spelled.found {
            level = level.join(found.level);
        }
    }
    level.join(unread_asks_all(cut, line))
}

/// What a Thread may do NOW, for the window that holds it (build137, t3: a Thread that goes on by itself at a limit's reset): the reading of a
/// Manager (`reading_of`: the row of the mode it is in where its card has one, else its start words) for the line its pane was started with,
/// which is a line of the shell and not the words of a process. The highest of what each command of the line reads as. `Unknown` for a line that
/// names no agent of a card, which no caller may take for a low level.
pub fn level_now_by(line: &str, mode: Option<&str>) -> Level {
    // A cut line is not told here: the one place that asks (`workspace/limit_go_on.rs`) holds a Thread that goes on by itself at anything but `Safe` and `Edits`, and `Unknown` is held as `Full` is.
    let (commands, _) = commands_in(line);
    commands.iter().filter_map(|words| reading_of(words, mode)).fold(Level::Unknown, |level, reading| level.join(reading.level))
}

/// What the lines of a start ask for, together: the highest of them.
pub fn asked_by_all<'a>(lines: impl IntoIterator<Item = &'a str>) -> Level {
    lines.into_iter().fold(Level::Unknown, |asked, line| asked.join(asked_by(line)))
}

/// The level of the agent that a process was started as, from the words of its command (what `procinfo::process_args` reads), for a Manager:
/// what its card says it is at least, raised by the words it was given, or `Full` where `cursio acp` was told `--approve all`. `None` where
/// the words name no agent of a card, which is a Manager whose level cannot be read.
pub fn level_of(argv: &[String]) -> Option<Level> {
    reading_of(argv, None).map(|reading| reading.level)
}

/// Which agent of a card the words of a start line name: the first of those `level_of` reads. `None` where they name none. It is how two panes are told to
/// hold the same agent or not (the loop of a pull request asks the agent it was turned on for and no other, `workspace::pr_loop`, b882).
pub fn agent_of(argv: &[String]) -> Option<VendorId> {
    spell(argv).found.first().map(|found| found.vendor)
}

/// Which agents of a card the commands of a start line name, each once, in the order of the line: the commands that `asked_by` and `level_by` read, asked for the names instead of the power. It is how
/// a pane that is typed a line is told what runs in it (`cd work && claude --resume` is Claude Code). A line that names none gives none; one that a bound cut short gives what stood before the cut.
pub fn agents_in(line: &str) -> Vec<VendorId> {
    let mut named = Vec::new();
    for words in &commands_in(line).0 {
        for found in spell(words).found {
            if !named.contains(&found.vendor) {
                named.push(found.vendor);
            }
        }
    }
    named
}

/// What a Manager may do NOW: the mode its Thread is in, where its card has a row for it that says a level, and else the words it was started with
/// (`level_of`) (build76, the owner's answer "Да: по текущему режиму, а где он неизвестен, по словам запуска"). `mode` is the id the Thread said, and
/// none where the server has heard none. `None` where the words name no agent of a card: a Manager that cannot be read, which no mode can make readable.
pub fn reading_of(argv: &[String], mode: Option<&str>) -> Option<Reading> {
    let spelled = spell(argv);
    // Cursio's own `--approve all` answers every ask of the agent, one that leaves plan mode too: no mode lowers what such a Manager may do.
    if spelled.approve_all {
        return Some(Reading { level: Level::Full, by_mode: None });
    }
    let found = spelled.found.first()?;
    // The row of the mode in the card of the agent that the words name, where it says a level; `Unknown` is the card's own "no statement".
    let row = mode.and_then(|id| mode_row(found.vendor.spec(), id)).filter(|row| row.level != Level::Unknown);
    Some(match row {
        Some(row) => Reading { level: row.level, by_mode: Some(row) },
        None => Reading { level: found.level, by_mode: None },
    })
}

/// The words of the agent that runs under a pane's shell, as it was started: those of the nearest program in the shell's process tree that
/// names an agent of a card (`level_of` reads them). The server reads it for a pane it holds, and a command line for a pane it was told of
/// (`--machine`, `worktree new`), by the same function, so that the two never disagree. `except` is a process to leave out: a command line
/// that reads the pane it was run in leaves out ITSELF, whose own words (`cursio worktree new t --agent claude`) name an agent that is not
/// the one in the pane. `None` where no such program is there, the pane has none, or its words cannot be read (a process that ended,
/// another user's).
pub fn agent_words_below(shell_pid: u32, except: Option<u32>) -> Option<Vec<String>> {
    if shell_pid == 0 {
        return None;
    }
    crate::procinfo::child_tree(shell_pid as crate::os_process::Pid)
        .into_iter()
        .filter(|pid| Some(*pid) != except)
        .filter_map(|pid| crate::procinfo::process_args(pid as crate::os_process::Pid))
        .find(|words| level_of(words).is_some())
}

/// `verdict_in` for a Manager of whom no mode is known: the words alone decide. No code of the program asks it since the command line was given the
/// mode too (build76, `PaneInfo.mode`); the tests that were written before the mode ask it, and it is what says that they still hold.
#[cfg(any(test, test_support))]
pub fn verdict(asked: Level, name: &str, manager_argv: Option<&[String]>) -> Result<(), String> {
    verdict_in(asked, name, manager_argv, None)
}

/// The refusal of a start that asks for `asked`, when the Manager, called `name`, has less; none when the start may go on. A Manager whose
/// words could not be read, or name no agent of a card, counts as `Safe`; one whose card says nothing is `Unknown` and is not refused anything;
/// a start that asks for nothing known is never refused. The words are the owner's, and start with `refused:` so that the command line
/// ends with the code of a refusal (exit 5). `mode` is the id of the mode that the Manager's Thread says it is in now, none where none was heard
/// (`reading_of`): the server and the command line both ask this one (build76), and a refusal that the mode decided names the mode.
pub fn verdict_in(asked: Level, name: &str, manager_argv: Option<&[String]>, mode: Option<&str>) -> Result<(), String> {
    if !asked.above(Level::Safe) {
        return Ok(());
    }
    let manager = manager_argv.and_then(|argv| reading_of(argv, mode));
    if asked.above(manager.map_or(Level::Safe, |reading| reading.level)) {
        // The mode is named when it is what decided: the person sees that the Manager is in plan mode now, not that it was started so.
        let has = match manager.and_then(|reading| reading.by_mode) {
            Some(row) => format!("{name} is in {} mode, which has less", row.name),
            None => format!("{name} has less"),
        };
        return Err(format!("refused: a worker does not get more power than its Manager: it asked {} and {has}; {ASK}", asked.asked_words()));
    }
    Ok(())
}

/// The last words of every refusal: the person is the way out.
const ASK: &str = "ask the user to start it";

/// The first character of a start line that the shell would take for a KEY of its line editor and not for a letter of the line: any control character but the two that end
/// a line (`\n`, `\r`). Backspace and Control-U take out what stands before them, Tab asks for a completion, Escape begins a sequence and Control-C drops the line, so the line
/// that runs is not the line that a reader saw: `echo # <Control-U>claude --dangerously-skip-permissions` reads as an `echo` with a comment and runs as the agent. A start line
/// is typed as it was given (`Server::type_start_line`) and nothing follows the keys of one, as `typed_line` follows the ones that an agent types by hand, so a helper's start
/// that holds one is refused whole (`editing_key_refusal`): nobody means a Backspace in the line that starts an agent. None for a line that holds none, whatever else is in it.
pub fn editing_key_in(line: &str) -> Option<char> {
    line.chars().find(|&ch| (ch < ' ' || ch == '\x7f') && ch != '\n' && ch != '\r')
}

/// The refusal of a start line that holds a key of the shell's line editor (`editing_key_in`): what was found, said by the name of the key, and the one way that is the person's.
pub fn editing_key_refusal(key: char) -> String {
    let name = match key {
        '\t' => "Tab".to_string(),
        '\x1b' => "Escape".to_string(),
        '\x08' | '\x7f' => "Backspace".to_string(),
        // The others by the letter that Control makes of them: 0x15 is Control-U, 0x03 is Control-C.
        control if (control as u32) < 0x20 => format!("Control-{}", char::from(control as u8 + 0x40)),
        other => other.escape_default().to_string(),
    };
    format!("refused: a start line may not hold a {name} key, which the shell reads as a key and not as text, so what runs is not the line that was read; {ASK}")
}

/// `refusal`, a refusal of `verdict_in`, with the way out that a card names put before its last words, where the level that the helper asked for is what its
/// start says by naming NO mode (`PowerTable::bare`): "a start that names no mode begins in auto: name one ..., or ask the user to start it". A helper that
/// asked in words (a mode it named, a flag that raises) has told what it asked and is refused as it always was, and so is the start of an agent whose plain
/// start asks for nothing. `lines` are the lines that the helper was started with and `asked` what `asked_by_all` made of them.
pub fn with_way_out<'a>(refusal: String, lines: impl IntoIterator<Item = &'a str>, asked: Level) -> String {
    let Some(way) = way_out_of(lines, asked) else {
        return refusal;
    };
    match refusal.strip_suffix(ASK) {
        Some(front) => format!("{front}{way}, or {ASK}"),
        None => refusal,
    }
}

/// The way out of the card whose plain start asked for `asked`: the first start among `lines` that is a plain start of an agent with a `bare` row and is
/// the one that asked for that much. None where no start of the lines is such.
fn way_out_of<'a>(lines: impl IntoIterator<Item = &'a str>, asked: Level) -> Option<&'static str> {
    let mut commands = Vec::new();
    for line in lines {
        commands_of(line, &mut commands);
    }
    let found = commands.iter().flat_map(|words| spell(words).found).find(|found| found.bare && found.asked == asked)?;
    found.vendor.spec().power.bare.map(|bare| bare.way_out)
}

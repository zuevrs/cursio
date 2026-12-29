//! The sessions that agents had before, as a project can go back to them.
//!
//! Claude Code, Codex, omp and pi keep each session they had in a file of their own
//! (`~/.claude/projects/<folder>/<id>.jsonl`, `~/.codex/sessions/<day>/rollout-*.jsonl`,
//! `~/.omp/agent/sessions/<folder>/<time>_<id>.jsonl`, `~/.pi/agent/sessions/<folder>/<time>_<id>.jsonl`), and can be
//! told to start again from one: `claude --resume <id>`, `codex resume <id>`, `omp --resume <id>`, `pi --session <id>`.
//! This reads those files, and only reads: it lists the ones of a project, the
//! newest first, each with the first thing the user asked, so that one can be
//! picked from the list. What a file has in it is not understood any further, and
//! what is not as expected is skipped: the formats are the agents' to change.
//!
//! Cursor Agent and OpenCode are here too, for the commands only: they keep their sessions where only they read them, so
//! none is listed from a file (the ones they say they have come from `session/list`, see `asked`), but each can be told to
//! go back to one in its own screen (`cursor-agent --resume <id>`, `opencode --session <id>`), as well as as a chat.

use crate::session_index::open_regular;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::collections::HashSet;
#[cfg(any(test, test_support))]
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod cli;
pub mod codex;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod hostile_more_tests;
// The second pass of the same audit, on what was written after the first: cells that run on Windows as well as on a Unix.
#[cfg(test)]
mod hostile_night2_tests;
#[cfg(test)]
mod codex_fixture;
#[cfg(test)]
mod digest_tests;
#[cfg(test)]
mod dsh_screen_tests;
#[cfg(test)]
mod same_session_tests;
// What each card types to start its screen, with an id and with none, and that a word that is no id is never typed.
#[cfg(test)]
mod resume_forms_tests;
#[cfg(test)]
mod no_turn_tests;
#[cfg(test)]
mod wall_pin_tests;
#[cfg(test)]
mod device_id_tests;
// What a person typed in a message that Codex's desktop app or its editor extension wrapped in context (`title_of` titles by it).
mod typed_request;
mod live;
// A session found by its id alone, wherever its agent filed it (what a Thread that knows an id asks, `live::has_content`).
mod filed;
#[cfg(all(any(test, test_support), feature = "offscreen"))]
pub use filed::off_for_test as by_id_off_for_test;
#[cfg(test)]
mod where_agents_file_it_tests;
#[cfg(test)]
mod thread_filed_tests;
#[cfg(test)]
mod one_off_cut_tests;
// How far a project's list reaches: the bound is for the project (build164 s2), and the cut to the newest comes after what the card does not list (s5).
#[cfg(test)]
mod project_bound_tests;
// omp 18.20 files a place under the person's home folder by the path below home (`-Projects`), which the list of a project there has to look for as well.
#[cfg(test)]
mod omp_home_names_tests;
// omp 19 writes a conversation on in a new file when the first is held by another program: the list has one row for the two.
#[cfg(test)]
mod omp_chain_tests;
// A project's list says whether it was cut from the one read of the files, and a list of every folder too (the card read the files a second time to find out).
#[cfg(test)]
mod counted_tests;
// The heads of the files that a list read are kept between lists, and a file that changed is read again.
#[cfg(test)]
mod head_index_lists_tests;
// What a run of the program read of a session's file is there for the next run, and a file that changed is read again.
#[cfg(test)]
mod digest_kept_tests;
// The first rows of a project's list from the newest files only.
#[cfg(test)]
mod first_rows_tests;
// The cut of a project's list to the newest rows leaves every agent its newest ones, so a busy agent does not push a quiet one out of the list.
#[cfg(test)]
mod fair_cut_tests;
// A Codex thread that went on in a second rollout after a rewind: found by its id, handed over, searched and listed as one.
#[cfg(test)]
mod codex_rewound_tests;

// The folder of a Claude Code project whose path is over 200 letters: the first 200 of its name, a dash and a hash.
#[cfg(test)]
mod claude_long_path_tests;
// The folder an agent made for a project, found by a name that Windows does not tell apart from another in the case of a letter (build228 t5).
#[cfg(all(test, windows))]
mod windows_folders_tests;
// The sessions of a project whose folder has Cyrillic letters, a space or the marks of a shell in its name, filed by each agent as its card says.
#[cfg(test)]
mod odd_names_tests;
#[cfg(all(test, windows))]
mod case_tests;
// The folder of a project typed as a prompt completes it (a separator at its end), which is the place that the agents named their folders after.
#[cfg(test)]
mod typed_root_tests;
// Cursor Agent's Thread store as the bridge sees it (`cursor_store`): whether a Thread has said anything, and the job of bringing a session over.
pub mod cursor_live;
// What the bridge does where the program on the computer is the unified one: nothing, for that program keeps one store.
#[cfg(test)]
mod cursor_live_unified_tests;
// What the last exchanges of a session said, read from the agent's own file at the moment a Thread goes back to it (build89).
pub mod tail;
// The same for OpenCode, which keeps no file: its last exchanges are read from its database through `sqlite3` (the card's reader, `VendorAskedStore::tail`).
pub mod opencode_tail;
#[cfg(any(test, test_support))]
pub mod opencode_fixture;
// The window's side of going back to a session: a build with no window has no use for them.
#[allow(unused_imports)]
pub use live::{Back, MADE_SLACK, Since, back_to, has_content_here, live_here, live_of, said, said_ids, written_here};
// The file of a session that an agent keeps as a file: the window asks it, and so do the readers of what a person set on an agent's screen (`vendors::session_picks`), which a build with no window compiles too.
pub use live::past_here;
// Where the agents of this computer keep their files: `cursio acp` asks it with a window and without one, to keep omp in the folder that its session was made in (b714).
pub use live::homes_here;
#[cfg(any(test, test_support))]
pub use live::homes_for_test;
// The sessions of every folder: the window's list of "All folders", and what `cursio sessions --find` looks through, so a build with no window has it too.
// The same list that also says whether it was cut (`everywhere::earlier_everywhere_counted`) is asked by its path, and only by the window's Sessions panel.
pub mod everywhere;
pub use everywhere::earlier_everywhere;
// What the default lists are made of: the folders of the Projects and what Cursio began, and the rest of an agent only when it is asked for.
pub mod begun;
pub mod scope;
#[cfg(test)]
mod scope_tests;
// What the heads of the files said, kept from one list to the next, so that a list of a thousand files is a thousand stats.
pub mod head_index;
// The sessions that run right now on this computer, whoever started them, for the group `Running` of the Sessions panel (design41):
// what each source says as plain data, and the one `merge` that makes a list of them.
mod running;
#[cfg(all(test, feature = "gui"))]
mod running_hostile_tests;
// Cursor Agent's persistent sessions, which are a list that a program can ask for without starting anything (build272). They are tmux sessions, so the
// reading is a Unix one, and a Windows is given a reader that says there is nothing to read (no row, no word).
#[cfg(unix)]
mod persistent;
#[cfg(unix)]
pub use persistent::cursor_persistent;
#[cfg(windows)]
pub fn cursor_persistent(_look: &Look) -> Reading {
    Reading::Absent
}
#[allow(unused_imports)]
pub use running::{Doing, Look, Memory, Reader, Reading, Running, Scope, Way, asked_clock, claude_registry, merge, roots_of, write_clock};
// Joining a session that runs (build273): what asking an agent's door for a second screen comes to, and the one function that asks it. Nothing starts an agent.
pub mod join;
#[cfg(all(test, feature = "gui"))]
mod join_tests;
// Only the tests of the group name how a session is known: the window reads it as a word (`Known::word`).
#[cfg(all(any(test, test_support), feature = "gui"))]
pub use running::Known;
#[cfg(all(test, feature = "gui"))]
mod running_tests;
#[cfg(all(test, feature = "gui"))]
#[cfg(unix)]
mod persistent_tests;
// What a person typed in omp's sessions, for the history window of a Thread (`ctrl+r`).
mod prompts;
#[cfg(all(test, feature = "gui"))]
mod prompts_hostile_tests;
#[cfg(test)]
mod prompts_earlier_tests;
// What the arrow up of a Thread of Gemini CLI brings back from the chat files of the project (`prompts::gemini_prompts`).
#[cfg(test)]
mod prompts_gemini_tests;
#[allow(unused_imports)]
pub use prompts::{MOST_PROMPTS, Prompt, earlier_prompts, omp_prompts};
// What "Write for me" leaves in an agent's own list of sessions: how it is told, left out of the lists and swept (`acp::write_within`).
pub mod one_off;

pub use cli::command;

// Where a session opens when it is asked for from a Thread that is up: the ONE rule (`fix198`). Only the window asks it, so the headless build names none of it (the module
// stays, for its tests walk the cards against the engine's own rule).
mod opening;
#[allow(unused_imports)]
pub use opening::{Opening, folder_name, folder_name_here};

/// The most of a file that is read to find what was asked first in it.
pub const HEAD: u64 = 384 * 1024;

/// The same for the one session that is looked up by its id (`Reach::one`): the thread that asks is not the one that draws, and
/// a first message that holds a file that was pasted whole is longer than `HEAD`.
const HEAD_OF_ONE: u64 = 16 << 20;

/// The most files of an agent that are looked into for the ones of a project.
const MOST_FILES: usize = 800;

/// The most files of each folder that are looked into for the session an agent is in right now (see `live`): that is asked on the
/// thread that draws, of the newest files, and a person has a few agents at a time.
const LIVE_FILES: usize = 20;

/// How far a listing of an agent's files reaches into a folder: at most `files` of them, the newest first, and none that was last
/// written before `since` (such a file is not opened: it is not what is asked for, and the head of one is up to `HEAD` bytes).
#[derive(Clone, Copy)]
pub struct Reach<'a> {
    pub files: usize,
    pub since: Option<SystemTime>,
    /// Only the session with this id, which is told by the name of its file (see `names`): it is wherever it is among the files,
    /// and not among the newest of them.
    pub only: Option<&'a str>,
}

impl Reach<'_> {
    /// Every file that the earlier sessions of a project may be in.
    pub const ALL: Reach<'static> = Reach { files: MOST_FILES, since: None, only: None };

    /// Only the newest `files` of an agent's files of a project.
    pub fn newest(files: usize) -> Reach<'static> {
        Reach { files, since: None, only: None }
    }

    /// The one session `id`, however old and however many files its folder has.
    pub fn one(id: &str) -> Reach<'_> {
        Reach { files: usize::MAX, since: None, only: Some(id) }
    }

    /// Whether a file last written at `at` is within reach.
    pub fn takes(self, at: SystemTime) -> bool {
        self.since.is_none_or(|since| at >= since)
    }

    /// Whether a file named `stem` (without its extension) can be the session that is wanted: any can, where no one is named.
    /// The id ends the name; the agents that put a time before it put one of `joiners` between.
    pub fn names(self, stem: &str, joiners: &[char]) -> bool {
        self.only.is_none_or(|id| stem == id || stem.strip_suffix(id).is_some_and(|before| before.ends_with(joiners)))
    }

    /// How much of a file is read to find what was asked first in it.
    pub fn head(self) -> u64 {
        if self.only.is_some() { HEAD_OF_ONE } else { HEAD }
    }
}

/// How long a title is, in characters.
const TITLE: usize = 90;

/// A file of Codex, omp or pi that was written to this recently belongs to a session
/// that is going on: it is not an earlier one.
pub const LIVE: Duration = Duration::from_secs(30);

/// How far ahead of this computer's clock a time may stand and still be read as now: two clocks, or a file that was written a hair ahead.
pub const SKEW: Duration = Duration::from_secs(5);

/// Whether a file last written at `at` is of a session that is going on at `now`: written less than `LIVE` ago, the rule that every list of earlier sessions
/// leaves one out by. The clock is read before the folders are walked, so a file that is written to meanwhile stands a hair ahead of it: that is a write that
/// has been, and so is any time up to `SKEW` ahead. A time that is further ahead is no write that has been (a clock that was set back, a file that came
/// from another computer).
pub fn written_lately(at: SystemTime, now: SystemTime) -> bool {
    match now.duration_since(at) {
        Ok(ago) => ago < LIVE,
        Err(ahead) => ahead.duration() <= SKEW,
    }
}
#[cfg(test)]
mod written_lately_tests;

/// A restart interrupted a turn in this exact Thread. An absent local file
/// is inconclusive while the adapter may still be writing the first turn.
/// Only the saved agent can try reopening it, with its normal launch checks.
pub fn interrupted_return(saved: &crate::config::SavedAgent, product: Product, session: &str) -> bool {
    saved.chat && saved.in_turn && saved.spoken && saved.product == Some(product)
        && saved.session.as_deref() == Some(session) && valid_session_id(session)
}

#[cfg(any(test, test_support))]
#[test]
fn an_interrupted_record_is_evidence_only_for_its_own_agent_and_id() {
    let mut saved = crate::config::SavedAgent {
        product: Some(Product::Codex),
        session: Some("r_809".into()),
        chat: true,
        in_turn: true,
        spoken: true,
        ..Default::default()
    };
    assert!(interrupted_return(&saved, Product::Codex, "r_809"));
    assert!(!interrupted_return(&saved, Product::Claude, "r_809"));
    assert!(!interrupted_return(&saved, Product::Codex, "r_810"));
    saved.in_turn = false;
    assert!(!interrupted_return(&saved, Product::Codex, "r_809"));
    saved.in_turn = true;
    saved.spoken = false;
    assert!(!interrupted_return(&saved, Product::Codex, "r_809"));
    saved.spoken = true;
    saved.session = Some("../outside".into());
    assert!(!interrupted_return(&saved, Product::Codex, "../outside"));
}

/// Whether `id` is a safe session identifier that can be passed on a command line, and that can be the stem of a file of Cursio's own (`<id>.json`, `<id>.log`).
pub fn valid_session_id(id: &str) -> bool {
    valid_session_id_on(id, cfg!(windows))
}

/// `valid_session_id` for a system that is said (a test says it, whatever machine it runs on). Where the system is Windows an id that is the name of a device (`con`, `nul`, `aux`,
/// `com1`, `lpt0`) is none: as a stem it is the console, the null device or a port there, and never a file that is written and read back.
fn valid_session_id_on(id: &str, windows: bool) -> bool {
    !id.is_empty() && !id.starts_with('-') && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') && !(windows && crate::os_fs::names_a_device(id))
}

/// Quotes a command-line word for a POSIX shell only when it contains characters outside `[A-Za-z0-9_./:=@-]`.
fn shell_word(word: &str) -> String {
    if !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | ':' | '=' | '@'))
    {
        word.to_string()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

crate::vendors::views::card_view! {
    /// The agents that keep sessions that can be gone back to: every card that says where its sessions are, in files of its own or as the agent
    /// says when it is asked (ACP `session/list`, see `asked`). Cursor Agent, OpenCode, Gemini CLI, dsh, Droid, Devin, Grok, Antigravity and Hermes Agent keep theirs where only they can read
    /// them, so none is listed from a file and a row goes back to the session in the agent's own screen or as a Thread; dsh's screen is the
    /// profile `tui` (`dsh --profile tui --resume <id>`), which exists only where the person made it (`has_screen`). pi is the agent that omp is a
    /// fork of: its sessions live under `$PI_CODING_AGENT_DIR/sessions/--<path-with-dashes>--/<timestamp>_<uuid>.jsonl`, starting with a
    /// `{"type":"session","version":3,"id":...,"timestamp":...,"cwd":...}` header on line 1 (verified against a real Pi 0.73.1 session,
    /// `src/sessions/pi_0.73.1_real_session.jsonl`; see `omp_head` for what else is verified and what has not been seen in a real file).
    Product { Claude, Codex, Omp, Pi, Cursor, OpenCode, Gemini, Dsh, Droid, Devin, Grok, Antigravity, Hermes }
}

impl TryFrom<crate::vendors::VendorId> for Product {
    type Error = ();

    fn try_from(vendor: crate::vendors::VendorId) -> Result<Self, Self::Error> {
        if Product::keeps_sessions(vendor.spec()) { Ok(Product(vendor)) } else { Err(()) }
    }
}

/// What a card is called in the JSON of a list of sessions, so that a list that an older Cursio wrote or a Cursio on another computer reads is
/// the same list (`SessionFacts::wire`), and a word that no card has is an error that names it.
impl Serialize for Product {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let place = Product::all().iter().position(|each| each == self).unwrap_or_default();
        serializer.serialize_unit_variant("Product", place as u32, self.wire())
    }
}

impl<'de> Deserialize<'de> for Product {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let word = String::deserialize(deserializer)?;
        Product::all()
            .iter()
            .copied()
            .find(|product| product.wire() == word)
            .ok_or_else(|| serde::de::Error::custom(format!("unknown variant `{word}`")))
    }
}

static PRODUCTS: crate::vendors::views::Derived<Product> = crate::vendors::views::Derived::new();

impl Product {
    /// Whether a card keeps sessions that can be gone back to: it says where they are, in files of its own or as the agent says when asked.
    fn keeps_sessions(card: &crate::vendors::VendorSpec) -> bool {
        card.sessions.is_some() || card.asked_sessions.is_some()
    }

    /// Every agent that keeps sessions, in the order of the registry.
    pub fn all() -> &'static [Product] {
        PRODUCTS.get(|cards| crate::vendors::views::ordered(cards, &[], Product::keeps_sessions, Product))
    }

    /// What it is called in the JSON of a list of sessions (its card's `session.wire`).
    fn wire(self) -> &'static str {
        self.spec().session.wire
    }

    /// What the agent is called, as the rail calls it.
    pub fn name(self) -> &'static str {
        self.spec().display_name
    }

    /// What the agent is called in what is kept of the user's choices: also the program that runs it in its own screen.
    pub fn key(self) -> &'static str {
        self.binary()
    }

    /// The binary that runs the agent in its own screen (`claude`, `codex`, `omp`, `pi`, `cursor-agent`, `opencode`).
    pub fn binary(self) -> &'static str {
        self.spec().tui_binary
    }

    /// Whether the agent keeps each session in a file of its own that `earlier` reads. Cursor Agent and OpenCode do not:
    /// what they had is what they say when asked, which is how their sessions come to be listed.
    pub fn keeps_files(self) -> bool {
        self.spec().keeps_local_session_files
    }

    /// What is typed in a shell to go back to a session. An id is only ever
    /// what the agent wrote as one; anything else is not typed.
    pub fn resume(self, id: &str) -> Option<String> {
        // Not one that begins with a dash either: typed after `--resume`, `-p` or `--dangerously-skip-permissions` is an option of
        // the agent and not an id (a session file or a far end can say anything for one).
        if !valid_session_id(id) {
            return None;
        }
        // The words are the card's: the agent's program and the flag or the subcommand that takes the id of a session.
        let words = self.spec().session.resume_words;
        if words.is_empty() {
            return None;
        }
        Some(format!("{} {id}", words.join(" ")))
    }

    /// Extracts 100% of the user's native flags and plugin arguments from an existing TUI or ACP command line,
    /// stripping only the `cursio acp ... --` wrapper, the leading agent/adapter binary, and any prior session-resume
    /// flags so that round-trip handoff never duplicates or drops user flags.
    pub fn preserve_native_args<S: AsRef<str>>(self, args: &[S]) -> Vec<String> {
        let raw: Vec<&str> = args.iter().map(AsRef::as_ref).collect();
        let slice = match raw.iter().position(|&w| w == "--") {
            Some(sep) if raw[..sep].iter().any(|&w| w == "acp" || w.contains("cursio") || w.contains("CURSIO_BIN")) => {
                &raw[sep + 1..]
            }
            _ => &raw[..],
        };

        // Strip leading adapter or agent binary prefix.
        let mut idx = 0;
        // On Windows what npm makes is `npx.cmd`, and a line that was copied from `where npx` names it so (build228 t6): it is npx all the same.
        if slice.first().is_some_and(|first| crate::vendors::without_program_extension(first).eq_ignore_ascii_case("npx")) {
            idx += 1;
            if slice.get(idx) == Some(&"-y") || slice.get(idx) == Some(&"--yes") {
                idx += 1;
            }
            if slice
                .get(idx)
                .is_some_and(|pkg| pkg.contains("acp") || pkg.contains("claude") || pkg.contains("codex") || pkg.contains("pi"))
            {
                idx += 1;
            }
        } else if let Some(&first) = slice.first() {
            let trimmed = first.trim_matches(['"', '\'']);
            let base = crate::os_paths::last_part(trimmed);
            if crate::vendors::by_binary(base)
                .and_then(|v| Product::try_from(v).ok())
                .is_some()
            {
                idx += 1;
                if matches!(slice.get(idx).copied(), Some("acp" | "--acp")) {
                    idx += 1;
                }
            }
        }

        // The two profiles of an agent whose forms are profiles (dsh's) are a form's own (`vendors::profile_forms`).
        let forms = self.spec().profile_forms;
        let form_profile = |name: &str| forms.is_some_and(|forms| forms.is_a_form(name));
        let mut out = Vec::new();
        while idx < slice.len() {
            let token = slice[idx];
            if token == "--acp" {
                idx += 1;
                continue;
            }
            // `--mode rpc` is how a Thread runs omp (its native protocol), and `--mode rpc-ui` is the same protocol with the questions of omp's
            // tools on the pipe (fix187): they are the adapter's own words, so they never go into omp's screen, where they would start the
            // screen in a mode that has no screen.
            if self == Product::Omp
                && let Some(found) = crate::acp::omp_mode::names_at(slice, idx)
            {
                idx += found.len;
                continue;
            }
            // The profile is the form's own word, as `--mode rpc` is omp's: `acp` is the Thread's and `tui` the screen's (`resume_args` and
            // `terminal` put theirs in front), so neither is carried over to the other form, where a second `--profile` would follow the first.
            if let Some(own) = forms
                && token == own.flag
                && slice.get(idx + 1).is_some_and(|name| form_profile(name))
            {
                idx += 2;
                continue;
            }
            if let Some(own) = forms
                && token.strip_prefix(own.flag).and_then(|rest| rest.strip_prefix('=')).is_some_and(form_profile)
            {
                idx += 1;
                continue;
            }
            if self == Product::Codex && token == "resume" {
                idx += 1;
                if slice.get(idx).is_some_and(|next| valid_session_id(next)) {
                    idx += 1;
                }
                continue;
            }
            // Antigravity's own screen goes back to a session by `--conversation <id>`: it is a session-resume flag as `--resume` is, and is taken out in the same way.
            if matches!(token, "--resume" | "--session") || (self == Product::OpenCode && token == "-s") || (self == Product::Antigravity && token == "--conversation") {
                idx += 1;
                if slice.get(idx).is_some_and(|next| !next.starts_with('-')) {
                    idx += 1;
                }
                continue;
            }
            if token.starts_with("--resume=") || token.starts_with("--session=") || (self == Product::Antigravity && token.starts_with("--conversation=")) {
                idx += 1;
                continue;
            }
            out.push(token.to_string());
            idx += 1;
        }
        out
    }

    /// Builds the argument list to resume session `id` in this product's native TUI while preserving 100% of the
    /// user's native flags and plugins from `extra_args`.
    pub fn resume_args<S: AsRef<str>>(self, id: &str, extra_args: &[S]) -> Option<Vec<String>> {
        self.resume_args_with(id, self.preserve_native_args(extra_args))
    }

    /// `resume_args` for words that are the agent's own flags already (`preserve_native_args`, and what the person's rule for the agent let through of them).
    fn resume_args_with(self, id: &str, native: Vec<String>) -> Option<Vec<String>> {
        if !valid_session_id(id) {
            return None;
        }
        let words = self.spec().session.resume_words;
        if words.is_empty() {
            return None;
        }
        let mut argv: Vec<String> = words.iter().map(|word| word.to_string()).chain(std::iter::once(id.to_string())).collect();
        argv.extend(native);
        Some(argv)
    }

    /// Builds the `cursio acp` argument list to start or load (`session/load`) a session in the Chat UI while
    /// preserving 100% of the user's native flags and plugins from `extra_args`.
    #[cfg(any(test, test_support))]
    pub fn acp_args<S: AsRef<str>>(self, session: Option<&str>, extra_args: &[S]) -> Option<Vec<String>> {
        let (name, adapter_cmd) = self.adapter()?;
        let mut argv = vec!["acp".to_string(), "--name".to_string(), name.to_string()];
        if let Some(id) = session {
            if !valid_session_id(id) {
                return None;
            }
            argv.push("--resume".to_string());
            argv.push(id.to_string());
        }
        argv.push("--".to_string());
        argv.extend(adapter_cmd.split_whitespace().map(str::to_string));
        argv.extend(self.preserve_native_args(extra_args));
        Some(argv)
    }

    /// Formats the shell command to resume `id` in the native TUI with `extra_args` preserved.
    pub fn resume_with_args<S: AsRef<str>>(self, id: &str, extra_args: &[S]) -> Option<String> {
        let argv = self.resume_args(id, extra_args)?;
        Some(argv.iter().map(|w| shell_word(w)).collect::<Vec<_>>().join(" "))
    }

    /// `resume_with_args` for the agent's own flags that a restart brings back (`carry_on`: the line's words after `preserve_native_args` and the person's rule for the agent). Each word is
    /// quoted for the shell here, so a value with a space in it comes back as one word.
    pub fn resume_with_words(self, id: &str, native: Vec<String>) -> Option<String> {
        let argv = self.resume_args_with(id, native)?;
        Some(argv.iter().map(|w| shell_word(w)).collect::<Vec<_>>().join(" "))
    }

    /// Formats the shell command to run or resume (`session/load`) a chat via `cursio acp` with `extra_args` preserved.
    pub fn chat_with_args<S: AsRef<str>>(self, session: Option<&str>, extra_args: &[S]) -> Option<String> {
        self.chat_with_words(session, &self.preserve_native_args(extra_args))
    }

    /// `chat_with_args` for the agent's own flags that a restart brings back (see `resume_with_words`).
    pub fn chat_with_words(self, session: Option<&str>, native: &[String]) -> Option<String> {
        let base = self.chat(session)?;
        if native.is_empty() {
            return Some(base);
        }
        let tail = native.iter().map(|w| shell_word(w)).collect::<Vec<_>>().join(" ");
        Some(format!("{base} {tail}"))
    }
}

impl Product {
    /// The agent that a name or a program is of: `claude`, `Claude Code`, `omp`, `pi`, `cursor-agent` and `opencode`, as the
    /// rail and the shell say them. A bare `cursor` is no one's: it is as likely to be the editor.
    pub fn named(name: &str) -> Option<Product> {
        let name = name.trim();
        for &product in Self::all() {
            let spec = product.spec();
            if name.eq_ignore_ascii_case(spec.tui_binary)
                || name.eq_ignore_ascii_case(spec.display_name)
            {
                return Some(product);
            }
        }
        if name.eq_ignore_ascii_case("claude-code") {
            return Some(Product::Claude);
        }
        None
    }

    /// The adapter that runs the agent over ACP, and the name it is shown by: omp speaks ACP itself, and
    /// Claude Code, Codex and pi through the adapters of the ACP registry, which tell what was said in a session as
    /// omp does (and which need `npx`; `pi-acp` runs the `pi` that is installed, so that has to be there as well).
    /// Cursor Agent and OpenCode speak it themselves, and their command is the one in their vendor specification.
    pub fn adapter(self) -> Option<(&'static str, &'static str)> {
        let spec = self.spec();
        let cmd = spec
            .default_acp_command
            .or_else(|| crate::agents::chat_command_of(spec.display_name))?;
        Some((spec.display_name, cmd))
    }

    /// What is typed in a shell to run the agent in its own screen: going back to a session, when there is one. A
    /// session is only ever what the agent wrote as an id. Whether there is a screen to type it in is `has_screen`'s to say.
    pub fn terminal(self, session: Option<&str>) -> Option<String> {
        match session {
            Some(id) => self.resume(id),
            // An agent whose screen is a profile has its own words for it, and is never typed bare (`vendors::profile_forms`).
            None => Some(match self.spec().profile_forms {
                Some(forms) => (forms.screen_command)(),
                None => self.key().to_string(),
            }),
        }
    }

    /// `terminal` for a screen that a Thread is switched to (`build176_switch_keeps_the_picks`): the agent's program, then the flags that its card has for the model and for how
    /// much it thinks (`vendors::terminal_picks`) and for the mode (`vendors::session_picks`) with the values the person picked in the Thread, and then what `terminal` goes on with (`--resume ID`, or a subcommand: Codex's
    /// flags are the program's own and come before its `resume`). A pick that the card has no flag for, one that is the agent's own choice (`default`), and a value that is not
    /// one of the card's words never reach the line, and every word is quoted for the shell: an agent whose help names no flag is started as `terminal` says.
    pub fn terminal_with(self, session: Option<&str>, picks: &[crate::chat::Setting]) -> Option<String> {
        self.terminal_with_in(session, picks, None)
    }

    /// `terminal_with` for a screen that begins in `cwd` on THIS computer (`fix294_claude_forced_level_respected`, A675): where the person's own settings force a level of effort the
    /// line carries no level (`TerminalPicks::words_in`): the agent ranks that level above the card's flag, and the screen says what the file says. None (a screen on another
    /// computer, whose files are not read here) and any other case give `terminal_with`'s line exactly.
    pub fn terminal_with_in(self, session: Option<&str>, picks: &[crate::chat::Setting], cwd: Option<&str>) -> Option<String> {
        self.terminal_with_on(session, picks, cwd, crate::vendors::cursor::kind::here())
    }

    /// `terminal_with_in` for a screen on the computer whose `cursor-agent` is the program of `kind` (`vendors::cursor::kind::on`): a screen that begins on another computer takes the words of the
    /// program that is there, and not those of the one on this computer.
    pub fn terminal_with_on(self, session: Option<&str>, picks: &[crate::chat::Setting], cwd: Option<&str>, kind: crate::vendors::cursor::kind::ProgramKind) -> Option<String> {
        let line = self.terminal(session)?;
        let spec = self.spec();
        let level_forced = cwd.is_some_and(|cwd| crate::vendors::forced_effort::forced_effort_in(spec, cwd).is_some());
        // The model, the level and the mode of the Thread, in the words of the program that is on the computer that runs the screen (Cursor Agent has two: `vendors::cursor::kind`; OpenCode has two, and the 2
        // takes neither the model nor the mode on its line, so they go on it only where its program is read as the 1 line: `vendors::opencode::here`). OpenCode's own program on another computer is out of
        // reach, so a screen there is the session's line and nothing else.
        let words = spec.screen_words_on(picks, level_forced, cwd.is_some(), kind);
        if words.is_empty() {
            return Some(line);
        }
        let flags = words.iter().map(|word| shell_word(word)).collect::<Vec<_>>().join(" ");
        Some(match line.split_once(' ') {
            Some((program, rest)) => format!("{program} {flags} {rest}"),
            None => format!("{line} {flags}"),
        })
    }

    /// Whether the agent has a screen of its own to go to where its pane runs (`local`: on this computer), which is what `terminal` and
    /// `resume` type. Every agent has one wherever its program is, except dsh: its screen is the profile `tui`, a folder the person makes
    /// in dsh's home, and a dsh that has none is only a Thread (`dsh --profile acp`). It is looked for in the home of this computer only:
    /// what is on another computer cannot be seen from here, and a Thread is what is always safe to open there.
    pub fn has_screen(self, local: bool) -> bool {
        match self.spec().profile_forms {
            Some(forms) => local && (forms.has_screen)(),
            None => true,
        }
    }

    /// What is typed in a shell to run the agent as a conversation: `cursio acp` runs it over the Agent Client
    /// Protocol, where it tells what was said, and the window shows it as a chat. Going back to a session of its
    /// own (`loadSession`), when there is one.
    pub fn chat(self, session: Option<&str>) -> Option<String> {
        let (name, agent) = self.adapter()?;
        let resume = match session {
            Some(id) => {
                self.resume(id)?;
                format!(" --resume {id}")
            }
            None => String::new(),
        };
        Some(format!("\"$CURSIO_BIN\" acp --name \"{name}\"{resume} -- {agent}"))
    }

    /// What is typed in a shell to go back to a session as a conversation.
    pub fn resume_as_chat(self, id: &str) -> Option<String> {
        self.chat(Some(id))
    }

    /// What a pane that goes back to a session is given: what is typed in its shell, and the session the pane is in from that
    /// moment. The pane has to know it itself: an agent whose hooks are not installed (or have not fired yet) never says which
    /// session it is in, and the other form of it would then begin another conversation instead of going back to this one.
    /// None for an id that is not typed (see `resume`). An agent with no screen on this computer (`has_screen`) goes back as a Thread
    /// whatever was asked: the one door that the screen's words come through for a row of the card and for the one search, so that
    /// neither types a command that fails at once.
    pub fn resume_pane(self, id: &str, as_chat: bool, local: bool) -> Option<(String, String)> {
        self.resume_pane_with(id, as_chat, |product| product.has_screen(local))
    }

    /// `resume_pane` with the fact of the screen given (`has_screen` reads the disk: a test says it for itself).
    fn resume_pane_with(self, id: &str, as_chat: bool, screen: impl FnOnce(Product) -> bool) -> Option<(String, String)> {
        let command = if as_chat || !screen(self) { self.resume_as_chat(id) } else { self.resume(id) }?;
        Some((command, id.to_string()))
    }
}

/// What a session is kept under among the names the user gave to sessions: the
/// agent, and the id that the agent wrote. Ids of different agents do not
/// meet, but the agent is in the key all the same.
pub fn name_key(product: Product, id: &str) -> String {
    format!("{}:{id}", product.key())
}

/// A session that is over, or at least not being worked in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Past {
    pub product: Product,
    pub id: String,
    /// What was asked first, in a line.
    pub title: String,
    /// The folder it was in: where it is gone back to from.
    pub cwd: PathBuf,
    /// When it was last written to.
    pub at: SystemTime,
    /// The file the agent keeps it in, when it is on this computer: what it used
    /// and how it ended are read from there (see `digest`).
    pub file: Option<PathBuf>,
    /// Whether the agent has put it away (Codex: `archived_sessions/`, or its database says so). Such a session is left out of
    /// a listing unless the listing asks for it.
    pub archived: bool,
    /// Whether `title` is the name that the agent shows it by (Codex Desktop's `thread_name`, or the title it keeps; for Claude Code the
    /// name a person gave it with `/rename`, or the title it wrote for the session) and not what was asked first.
    pub named: bool,
}

/// A session as one computer tells it to a window on another: how long ago it
/// was last written to, and not when, for two computers do not keep one time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    pub product: Product,
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub secs_ago: u64,
    /// What `Past` says of the same (an older Cursio says neither, and neither is then the case).
    #[serde(default, skip_serializing_if = "unset")]
    pub archived: bool,
    #[serde(default, skip_serializing_if = "unset")]
    pub named: bool,
}

/// Whether a flag is not set: a session says it is archived or named when it is, and nothing when it is not.
fn unset(flag: &bool) -> bool {
    !*flag
}

impl Past {
    /// What a computer says of it, at `now` by its own clock.
    pub fn told(&self, now: SystemTime) -> Told {
        Told {
            product: self.product,
            id: self.id.clone(),
            title: self.title.clone(),
            cwd: self.cwd.to_string_lossy().into_owned(),
            secs_ago: now.duration_since(self.at).unwrap_or_default().as_secs(),
            archived: self.archived,
            named: self.named,
        }
    }
}

impl Told {
    /// The session, as it is when it is heard at `now` by the clock of the one that hears it.
    pub fn past(&self, now: SystemTime) -> Past {
        Past {
            product: self.product,
            id: self.id.clone(),
            // What another computer says is read as a title is: one line of words, and short.
            title: shorten(&words_of(&self.title), TITLE),
            cwd: PathBuf::from(&self.cwd),
            at: now.checked_sub(Duration::from_secs(self.secs_ago)).unwrap_or(SystemTime::UNIX_EPOCH),
            file: None,
            archived: self.archived,
            named: self.named,
        }
    }
}

/// The wall-clock time for session relative ages and day buckets; frozen in deterministic offscreen scene runs.
pub fn wall_now() -> SystemTime {
    #[cfg(any(test, test_support))]
    if let Some(pinned) = TEST_WALL.with(std::cell::Cell::get) {
        return pinned;
    }
    if crate::motion_flags::deterministic_clock() {
        let fixed_utc = UNIX_EPOCH + Duration::from_secs(1_791_993_600);
        let offset = utc_offset(fixed_utc);
        return if offset >= 0 {
            fixed_utc - Duration::from_secs(offset as u64)
        } else {
            fixed_utc + Duration::from_secs((-offset) as u64)
        };
    }
    SystemTime::now()
}

#[cfg(any(test, test_support))]
std::thread_local! {
    /// What `wall_now()` says on this test thread while a `WallPin` is held (none: the system's clock, as in a process that is not a test).
    static TEST_WALL: std::cell::Cell<Option<SystemTime>> = const { std::cell::Cell::new(None) };
}

/// Holds `wall_now()` of ONE test thread at an instant (a window is one thread, and tests run each on their own), and puts back what it said before
/// when it is dropped, also when the test panics, so that a test that is run later on the same thread finds the clock it would have found.
#[cfg(any(test, test_support))]
pub struct WallPin {
    prev: Option<SystemTime>,
}

#[cfg(any(test, test_support))]
impl Drop for WallPin {
    fn drop(&mut self) {
        let prev = self.prev;
        TEST_WALL.with(|slot| slot.set(prev));
    }
}

/// Pins `wall_now()` on this test thread to `at`. The window's own wall clock (`chat_ui::when::wall`) is this plus the virtual milliseconds that a test
/// moves (`widgets::advance_clock`), so a test that reads a day, a time of day or an age is no longer at the mercy of the hour it is run in (b671: an
/// hour of virtual talk that began at 23:10 crossed the real midnight and drew a line for a new day that the test said must not be there).
#[cfg(any(test, test_support))]
pub fn pin_wall_in_test(at: SystemTime) -> WallPin {
    let prev = TEST_WALL.with(|slot| slot.replace(Some(at)));
    WallPin { prev }
}

/// The instant that a window test that steps the clock starts at: 12:00 on 2026-10-14 by the clock of the place the test runs in (a Thread of a few
/// hours stays in that day, and 25 hours later is the next one, wherever the Mac is). The place's offset is asked at the noon of a clock that is
/// UTC and then again at the instant that gave, so that a place whose clock changes by an hour on that day still reads twelve.
#[cfg(any(test, test_support))]
pub fn test_noon() -> SystemTime {
    let noon_utc = UNIX_EPOCH + Duration::from_secs(1_791_979_200);
    let shifted = |offset: i64| if offset >= 0 { noon_utc - Duration::from_secs(offset as u64) } else { noon_utc + Duration::from_secs((-offset) as u64) };
    shifted(utc_offset(shifted(utc_offset(noon_utc))))
}

/// The sessions of a project on this computer that are over, as they are told
/// to a window on another one.
pub fn earlier_here(root: &Path, most: usize) -> Vec<Told> {
    let now = wall_now();
    match Homes::here() {
        Some(homes) => earlier_listed(root, &homes, most, now).iter().map(|past| past.told(now)).collect(),
        None => Vec::new(),
    }
}

/// Where the agents keep what they remember.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Homes {
    pub claude: PathBuf,
    pub codex: PathBuf,
    pub omp: PathBuf,
    pub pi: PathBuf,
}

impl Homes {
    /// As the agents find theirs: the folder the environment says, else the
    /// one in the home folder.
    pub fn of(
        home: &Path,
        claude: Option<PathBuf>,
        codex: Option<PathBuf>,
        omp: Option<PathBuf>,
        pi: Option<PathBuf>,
    ) -> Homes {
        let named = |dir: Option<PathBuf>, otherwise: &str| match dir {
            Some(dir) if dir.is_absolute() => dir,
            _ => crate::os_paths::below(home, otherwise),
        };
        Homes {
            claude: named(claude, crate::vendors::claude::SPEC.default_home_rel),
            codex: named(codex, crate::vendors::codex::SPEC.default_home_rel),
            omp: named(omp, crate::vendors::omp::SPEC.default_home_rel),
            pi: named(pi, crate::vendors::pi::SPEC.default_home_rel),
        }
    }

    /// The ones of this user, from the environment. omp and pi are told their folder by the same variable
    /// (`PI_CODING_AGENT_DIR`: omp is a fork of pi), so where it is set they have one folder between them; where it is not, each follows the account of its own that is in use.
    pub fn here() -> Option<Homes> {
        Homes::here_for(None)
    }

    /// `here` for the work in `folder`: where the project of that folder works on an account of its own (`accounts::use_for_project_in`), the account that holds the sessions of the folder is that
    /// one; everywhere else, and for no folder, it is the one in use.
    pub fn here_for(folder: Option<&Path>) -> Option<Homes> {
        Homes::here_by(|product| crate::accounts::active_env_for(product, folder))
    }

    /// `here_for` as the thread that draws the window may ask it: whether the folder is in a project with an account of its own is what the window last heard (`accounts::active_env_kept`), so no
    /// project's disk is waited for. A project that has not answered yet counts as not holding the folder, and the account in use is the answer until it has.
    pub fn here_kept_for(folder: Option<&Path>) -> Option<Homes> {
        let base = crate::accounts::accounts_dir();
        Homes::here_by(|product| crate::accounts::active_env_kept(&base, product, folder))
    }

    /// `here_for` with the way that the account of an agent is asked given: the folder of the account that the agent works on, or none for an agent that has no account in use.
    fn here_by(account: impl Fn(Product) -> Option<(&'static str, PathBuf)>) -> Option<Homes> {
        let home = crate::procinfo::home()?;
        let env = |name: &str| crate::moved_homes::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from);
        let env_of = |spec: &crate::vendors::VendorSpec| spec.config_env_vars.iter().find_map(|name| env(name));
        let active_home = |product: Product| account(product).map(|(_, dir)| dir).filter(|dir| profile_dir_has_sessions(product, dir));
        Some(Homes::of(
            &home,
            env_of(&crate::vendors::claude::SPEC).or_else(|| active_home(Product::Claude)),
            env_of(&crate::vendors::codex::SPEC).or_else(|| active_home(Product::Codex)),
            env_of(&crate::vendors::omp::SPEC).or_else(|| active_home(Product::Omp)),
            env_of(&crate::vendors::pi::SPEC).or_else(|| active_home(Product::Pi)),
        ))
    }

    /// Resolves agent homes from `home`, `accounts_base`, and environment variable overrides.
    /// An active account profile directory overrides the default home only when it already contains session data.
    #[cfg(any(test, test_support))]
    pub fn here_in(home: &Path, accounts_base: &Path, env: impl Fn(&str) -> Option<PathBuf>, now: i64) -> Homes {
        Homes::here_for_in(home, accounts_base, env, now, None)
    }

    /// `here_in` for the work in `folder` (`here_for`).
    #[cfg(any(test, test_support))]
    pub fn here_for_in(home: &Path, accounts_base: &Path, env: impl Fn(&str) -> Option<PathBuf>, now: i64, folder: Option<&Path>) -> Homes {
        let env_of = |spec: &crate::vendors::VendorSpec| spec.config_env_vars.iter().find_map(|name| env(name));
        let active_home = |product: Product| {
            crate::accounts::active_env_for_in(accounts_base, product, folder, now)
                .map(|(_, dir)| dir)
                .filter(|dir| profile_dir_has_sessions(product, dir))
        };
        Homes::of(
            home,
            env_of(&crate::vendors::claude::SPEC).or_else(|| active_home(Product::Claude)),
            env_of(&crate::vendors::codex::SPEC).or_else(|| active_home(Product::Codex)),
            env_of(&crate::vendors::omp::SPEC).or_else(|| active_home(Product::Omp)),
            env_of(&crate::vendors::pi::SPEC).or_else(|| active_home(Product::Pi)),
        )
    }
}

/// Whether an account profile directory has session data of its own, so an empty newly added profile does not hide
/// existing sessions in the default home folder (`~/.claude`, `~/.codex`, `~/.omp/agent`).
pub fn profile_dir_has_sessions(product: Product, dir: &Path) -> bool {
    match product.spec().sessions {
        Some(store) => store.profile_has_sessions(dir),
        None => profile_subdir_has_sessions(dir, dir),
    }
}

/// Whether `sub` (an agent's session directory inside account profile `dir`) or `dir` itself holds non-metadata entries.
pub fn profile_subdir_has_sessions(dir: &Path, sub: &Path) -> bool {
    std::fs::read_dir(sub).is_ok_and(|mut entries| entries.next().is_some())
        || std::fs::read_dir(dir).is_ok_and(|entries| {
            entries.flatten().any(|e| {
                let name = e.file_name();
                let s = name.to_string_lossy();
                !matches!(
                    s.as_ref(),
                    "claude-limits.json" | "limits.json" | "last-error.txt" | "projects" | "sessions"
                )
            })
        })
}

#[cfg(any(test, test_support))]
pub use crate::vendors::claude::project_folder as claude_folder;
pub use crate::vendors::codex::{all_codex, all_codex_archived};
#[cfg(any(test, test_support))]
pub use crate::vendors::omp::project_folder as omp_folder;
pub use crate::vendors::claude::{claude_head, claude_live};
#[cfg(any(test, test_support))]
pub use crate::vendors::claude::claude_sessions;
#[cfg(any(test, test_support))]
pub use crate::vendors::codex::codex_sessions;
pub use crate::vendors::omp::omp_head;
#[cfg(any(test, test_support))]
pub use crate::vendors::omp::omp_sessions;

/// The sessions of a project that are not being worked in, the newest first, at
/// most `most` of them (cut by time, but each agent keeps its newest 25: `fair_cut`). A session in a folder inside the project is the
/// project's.
pub fn earlier(root: &Path, homes: &Homes, most: usize, now: SystemTime) -> Vec<Past> {
    earlier_where(root, homes, most, now, |_| true)
}

/// Every place that the sessions of the project at `root` may be said to have been in: the agents say where they were as the system tells them (a program's folder
/// never goes through a link), and the shell may say it as it was typed: both are the project. A folder as a prompt completes it has a separator at its end: the
/// place is the same without it, a `Path` takes no notice of it, but the name that Claude Code gives its folder is made of the letters of the text
/// (`project_folder`), so the folder without it is a root of its own where the text is another. The copies of the project (`projects::copies_of`) are its places too.
pub fn project_roots(root: &Path) -> Vec<PathBuf> {
    let mut roots = vec![root.to_path_buf()];
    let plain: PathBuf = root.components().collect();
    if plain.as_os_str() != root.as_os_str() {
        roots.push(plain);
    }
    if let Some(real) = real_place(root)
        && real != root
    {
        roots.push(real);
    }
    for copy in crate::projects::copies_of(root) {
        if let Some(real) = real_place(&copy.root)
            && real != copy.root
            && !roots.contains(&real)
        {
            roots.push(real);
        }
        if !roots.contains(&copy.root) {
            roots.push(copy.root);
        }
    }
    roots
}

/// `earlier`, with the rows that `keep` refuses left out BEFORE the cut to the newest `most`: a project whose newest rows are what the card
/// does not list (dsh's logs, the one-offs of `Write for me`) would otherwise have them take the places of sessions that are listed, and show
/// fewer than `most` rows, with no `More sessions`, while real sessions stood behind them (build164 s5).
fn earlier_where(root: &Path, homes: &Homes, most: usize, now: SystemTime, keep: impl Fn(&Past) -> bool) -> Vec<Past> {
    earlier_where_counted(root, homes, most, now, keep, Reach::ALL).0
}

/// `earlier_where`, and with the rows how many there were before the cut to `most`: more than `most` is a list that was cut, which a second read for `most + 1` rows used to be
/// asked to tell (the cut keeps `most` rows whenever there are more of them, so the two say the same, and the files are read once).
fn earlier_where_counted(root: &Path, homes: &Homes, most: usize, now: SystemTime, keep: impl Fn(&Past) -> bool, reach: Reach<'_>) -> (Vec<Past>, usize) {
    earlier_where_counted_in(&project_roots(root), homes, most, now, keep, reach)
}

/// `earlier_where_counted` for any set of places, which is what the default scope reads (`scope`): the places of every Project at once, and the folders that begun sessions were in.
fn earlier_where_counted_in(roots: &[PathBuf], homes: &Homes, most: usize, now: SystemTime, keep: impl Fn(&Past) -> bool, reach: Reach<'_>) -> (Vec<Past>, usize) {
    let mut all = Vec::new();
    for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
        // In one folder that both are told to keep their sessions in, whose is which cannot be told: they are omp's, as
        // they were before pi was known (one that is listed twice would be gone back to as two).
        if product == Product::Pi && homes.pi == homes.omp {
            continue;
        }
        if let Some(store) = product.spec().sessions {
            all.extend(store.sessions(roots, store.home_in(homes), now, false, reach));
        }
    }
    // What the heads said of the files is written down for the next list (`head_index`).
    head_index::flush();
    // A session that a Thread of this folder recorded and that omp or pi filed in another folder (omp, begun in the home folder, works in `/tmp`): the
    // Thread knows the folder it was begun in, the agent's file says only where the agent was (`filed::recorded_in`, fix174).
    let recorded = filed::recorded_in(roots, homes, now, &all);
    all.extend(recorded);
    for dir in dsh_session_dirs(homes) {
        all.extend(crate::vendors::dsh::dsh_past_sessions(roots, &dir, now));
    }
    all.retain(|past| keep(past));
    all.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    // One session that lies in two files (a backup or a sync leaves a copy with the same lines, and so the same id) is one row, and it is the newer
    // file's: the older would be gone back to as a second session, and what it used would be counted twice. A row with no id is told from none.
    let mut seen = std::collections::HashSet::new();
    all.retain(|past| past.id.is_empty() || seen.insert((past.product, past.id.clone())));
    let total = all.len();
    (fair_cut(all, most), total)
}

/// How many of its newest rows each agent keeps in the cut of a list whatever the times of the other agents' rows are (`fair_cut`).
const PER_AGENT: usize = 25;

/// `rows`, which are the newest first, cut to at most `most` rows: the newest by time, except that each agent keeps its newest `PER_AGENT` rows (all it has
/// where it has fewer, and where `most` has not the room for as many for each agent, as many as it has the room for), and the places that are left go to
/// the newest of the other rows. The rows stay in the order they were in. A cut by time alone gave all its places to an agent that is at work every day,
/// and the older sessions of an agent that is used less were never in the list, however many of them there were on the disk.
fn fair_cut(rows: Vec<Past>, most: usize) -> Vec<Past> {
    if rows.len() <= most {
        return rows;
    }
    let agents = rows.iter().map(|past| past.product).collect::<HashSet<_>>().len().max(1);
    let share = PER_AGENT.min(most / agents);
    let mut taken: HashMap<Product, usize> = HashMap::new();
    let mut keep: Vec<bool> = rows
        .iter()
        .map(|past| {
            let count = taken.entry(past.product).or_default();
            *count += 1;
            *count <= share
        })
        .collect();
    let room = most - keep.iter().filter(|kept| **kept).count();
    for place in keep.iter_mut().filter(|kept| !**kept).take(room) {
        *place = true;
    }
    rows.into_iter().zip(keep).filter_map(|(past, kept)| kept.then_some(past)).collect()
}

/// What the Sessions card lists of a project from files: `earlier` without the agents whose list is what they say they have
/// (`VendorSpec::asked_sessions`, one of the two ways a product has: its rows come from asking it, with the titles and the ids it
/// gives). dsh is one. `earlier` keeps dsh's logs for `Spend`, which reads what a session used; as rows of the card they shadowed what
/// dsh says of the same session with a row named `dsh session`, and with the id of the log's own event, which is not the one that dsh
/// resumes (the card lost its times and its fold, and `dsh_history_gui.sh` saw `session/resume` asked for another id). The one-off sessions of
/// `Write for me` are left out as well (`one_off`): `earlier` keeps them for `Spend`, which reads what a session used. They are left out
/// BEFORE the cut to the newest `most`, so that a project of 150 one-offs and 100 sessions lists its 100 (build164 s5).
pub fn earlier_listed(root: &Path, homes: &Homes, most: usize, now: SystemTime) -> Vec<Past> {
    earlier_listed_counted(root, homes, most, now).0
}

/// `earlier_listed` and whether the project has more sessions than the `most` that it returns: the Sessions card asks for both of the one read of the files.
pub fn earlier_listed_counted(root: &Path, homes: &Homes, most: usize, now: SystemTime) -> (Vec<Past>, bool) {
    let (rows, total) = earlier_where_counted(root, homes, most, now, listed_by_files, Reach::ALL);
    (rows, total > most)
}

/// What the card lists of files: not the agents whose list is what they say they have, and not the one-offs.
fn listed_by_files(past: &Past) -> bool {
    past.product.spec().asked_sessions.is_none() && !one_off::hidden(past)
}

/// How many of the newest files of each agent the first read of a project's list looks into (`earlier_listed_first`, and the sheet of omp's sessions' first rows).
pub const FIRST_FILES: usize = 48;

/// The newest rows of what `earlier_listed` lists, from the newest files of each agent only, so that the first rows of a project with thousands of sessions are known as soon as a
/// few dozen files are read, and not when the heads of all of them are (the Sessions card shows them at once and reads the rest behind them). The rows are the newest of those files:
/// an agent whose files are mostly of other projects (Codex keeps one folder for all) may have fewer here than it has.
pub fn earlier_listed_first(root: &Path, homes: &Homes, most: usize, now: SystemTime) -> Vec<Past> {
    earlier_where_counted(root, homes, most, now, listed_by_files, Reach::newest(FIRST_FILES)).0
}

fn dsh_session_dirs(homes: &Homes) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    let parent = homes.claude.parent().unwrap_or(&homes.claude);
    if crate::procinfo::home().as_deref() == Some(parent) {
        dirs.push(crate::vendors::dsh::dsh_sessions());
    }
    let dot_dsh = parent.join(".dsh").join("sessions");
    if !dirs.contains(&dot_dsh) {
        dirs.push(dot_dsh);
    }
    let plain_dsh = parent.join("dsh").join("sessions");
    if !dirs.contains(&plain_dsh) {
        dirs.push(plain_dsh);
    }
    dirs
}

/// What the user asked, in a message: a text, or a list of
/// parts of which the first that is words is the one.
pub fn asked(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => title_of(text),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| part.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .find_map(title_of),
        _ => None,
    }
}

// ---- what a session used, and how it ended -----------------------------------

/// The tokens a session used, in three kinds. What a model is given that it has
/// not read before (`fresh`, with what is put in its cache) and what it wrote
/// (`out`) are what a session is said to cost; what it read again from its
/// cache (`cached`) is a much larger number, and is told apart so that it does
/// not make the other look small.
///
/// A Claude session also says how long what it put in the cache is kept, and a long write costs more than a short one, so the two
/// kinds of write are counted apart as well, each a part of `fresh` (it is still counted there, so that no count of tokens moves).
/// A session that does not say (an older file, another agent) has neither, and what it wrote is priced as what it was given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub fresh: u64,
    pub out: u64,
    pub cached: u64,
    /// The part of `fresh` that was written to the cache for five minutes, which the vendor charges 1.25 times the input price for.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub wrote_5m: u64,
    /// The part of `fresh` that was written to the cache for an hour, which the vendor charges twice the input price for.
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub wrote_1h: u64,
}

impl Usage {
    /// What a session cost, in tokens.
    pub fn total(self) -> u64 {
        self.fresh.saturating_add(self.out)
    }

    pub fn add(&mut self, other: Usage) {
        self.fresh = self.fresh.saturating_add(other.fresh);
        self.out = self.out.saturating_add(other.out);
        self.cached = self.cached.saturating_add(other.cached);
        self.wrote_5m = self.wrote_5m.saturating_add(other.wrote_5m);
        self.wrote_1h = self.wrote_1h.saturating_add(other.wrote_1h);
    }
}

/// What one model used, in a session or in some days. `model` is none for the turns that do not say which model they were:
/// they are counted apart, as "other", and a model is never guessed for them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByModel {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub usage: Usage,
}

fn is_zero_u64(v: &u64) -> bool {
    *v == 0
}

/// What a session used and how it ended, as one computer tells it to a window on another: how long ago
/// it was last at work (and not when, for two computers do not keep one time), the project it was in,
/// and what its file says of it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsedTold {
    pub root: String,
    pub product: Product,
    pub id: String,
    pub secs_ago: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// What each model of the session used, which add up to `usage`. A Cursio that is older does not tell, and the whole of what
    /// it used is then "other".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub models: Vec<ByModel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recap: Option<String>,
    /// Recorded dollar cost of the session in nanodollars when present in the session file (`message.usage.cost.total`).
    #[serde(default, skip_serializing_if = "is_zero_u64")]
    pub cost_nanos: u64,
}

impl UsedTold {
    /// What was read of the session, as the sessions' panel holds it.
    pub fn digest(&self) -> Digest {
        Digest { usage: self.usage, models: self.models.clone(), recap: self.recap.clone(), cost_nanos: self.cost_nanos }
    }

    /// The session as a row of what was used, at `now` by the clock of the one that hears it; none when
    /// it used nothing.
    pub fn used(&self, now: SystemTime) -> Option<Used> {
        Some(Used {
            product: self.product,
            root: PathBuf::from(&self.root),
            at: now.checked_sub(Duration::from_secs(self.secs_ago)).unwrap_or(UNIX_EPOCH),
            usage: self.usage?,
            models: self.models.clone(),
            cost_nanos: self.cost_nanos,
        })
    }
}

/// What the sessions that are over used, in these projects: the newest `most` of each, and only those that
/// were at work within `within` (any, when it is none). For a computer to tell another what its agents did.
pub fn used_in(homes: &Homes, roots: &[PathBuf], most: usize, within: Option<Duration>, now: SystemTime) -> Vec<UsedTold> {
    let mut told = Vec::new();
    let mut disk_ids = std::collections::HashSet::new();
    for root in roots {
        for past in earlier(root, homes, most, now) {
            let ago = now.duration_since(past.at).unwrap_or_default();
            if within.is_some_and(|within| ago > within) {
                continue;
            }
            let Some(digest) = digest(&past) else { continue };
            if digest.usage.is_none() && digest.recap.is_none() {
                continue;
            }
            if digest.usage.is_some() {
                disk_ids.insert((past.product, past.id.clone()));
            }
            told.push(UsedTold {
                root: root.to_string_lossy().into_owned(),
                product: past.product,
                id: past.id,
                secs_ago: ago.as_secs(),
                usage: digest.usage,
                models: digest.models,
                recap: digest.recap,
                cost_nanos: digest.cost_nanos,
            });
        }
    }
    keep_digests();
    told.extend(crate::thread_usage::used_told_for(roots, &disk_ids, within, now));
    told
}

/// The same, for the sessions of this computer's own agents.
pub fn used_here(roots: &[PathBuf], most: usize, within: Option<Duration>) -> Vec<UsedTold> {
    match Homes::here() {
        Some(homes) => used_in(&homes, roots, most, within, wall_now()),
        None => Vec::new(),
    }
}

/// What reading a session's file gave: what it used, and the last thing the
/// agent said (its first sentence).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Digest {
    #[serde(default)]
    pub usage: Option<Usage>,
    /// What each model used, which add up to `usage`; the turns that did not say their model are one part with none.
    #[serde(default)]
    pub models: Vec<ByModel>,
    #[serde(default)]
    pub recap: Option<String>,
    /// Recorded dollar cost of the session in nanodollars when present in the session file (`message.usage.cost.total`).
    #[serde(default)]
    pub cost_nanos: u64,
}

/// What a digest was made by, in the name that a file of a session is kept under (`head_index`): a change in what a digest adds up or in how a line is read makes it a higher number, so
/// that what an older build kept of a file is never believed.
const KEPT_AS: u32 = 1;

/// The name under which what was read of a file of `product` is kept between runs of the program.
fn kept_kind(product: Product) -> String {
    format!("digest{KEPT_AS} {}", product.wire())
}

/// The longest a file is that is read through for its digest: past that it is
/// not worth the wait.
const MOST_DIGESTED: u64 = 256 * 1024 * 1024;

/// How long a recap is, in characters.
const RECAP: usize = 110;

/// How many files are remembered at once. The Usage block can be asked for 30 days, and a busy month is a few hundred sessions of
/// the projects of a window: with fewer places than that, each look at a month read all of them again, as the one that came
/// before did. A digest is a few hundred bytes, so this is about a megabyte at the most.
const MOST_KNOWN: usize = 4096;

/// How many bytes at the head of a session file are hashed so that a rotated or rewritten file is read from byte 0.
const HEAD_CHECK: usize = 4096;

/// What a file was like when it was read, how far its complete lines reached, and the running fold and digest at that offset.
#[derive(Clone)]
struct KnownUsage {
    product: Product,
    mtime: SystemTime,
    len: u64,
    offset: u64,
    head_len: usize,
    head_hash: u64,
    fold: Fold,
    digest: Digest,
}

#[cfg(any(test, test_support))]
thread_local! {
    static DIGEST_OPENS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static DIGEST_BYTES: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

struct Counted<R>(R);

impl<R: Read> Read for Counted<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let read = self.0.read(buf)?;
        #[cfg(any(test, test_support))]
        DIGEST_BYTES.with(|bytes| bytes.set(bytes.get().saturating_add(read as u64)));
        Ok(read)
    }
}

impl<R: Seek> Seek for Counted<R> {
    fn seek(&mut self, pos: SeekFrom) -> std::io::Result<u64> {
        self.0.seek(pos)
    }
}

/// Fast deterministic hash of the first up-to-4-KiB bytes of a session file.
fn head_hash(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// What was read of the files already, and what they were like then: a file
/// that has not changed is not read again, and one that grew is read only from
/// the end of its last complete line.
fn digests() -> &'static Mutex<HashMap<PathBuf, KnownUsage>> {
    static KNOWN: OnceLock<Mutex<HashMap<PathBuf, KnownUsage>>> = OnceLock::new();
    KNOWN.get_or_init(Mutex::default)
}

/// What a session used and how it ended, from its file. A file that has not
/// changed is returned from cache without opening it; a file that grew with the
/// same head is read only from the previous complete-line offset; a file that
/// shrank or had its head rewritten is read again from byte 0.
pub fn digest(past: &Past) -> Option<Digest> {
    let path = past.file.as_ref()?;
    let mut digest = digest_of(past.product, path)?;
    if past.product == Product::Codex {
        // A thread that Codex went on in a second file after a rewind used what each of its files used: the turns that the rewind took
        // away were paid for all the same.
        for earlier in codex::pieces(path).iter().filter(|piece| piece.path != *path) {
            if let Some(used) = digest_of(past.product, &earlier.path) {
                digest = digest.and(used);
            }
        }
    }
    Some(digest)
}

/// What the file of a session used and how it ended, by itself (see `digest`).
fn digest_of(product: Product, path: &Path) -> Option<Digest> {
    let meta = std::fs::metadata(path).ok()?;
    let (mtime, len) = (meta.modified().ok()?, meta.len());
    if len > MOST_DIGESTED {
        return None;
    }
    let previous = if let Ok(known) = digests().lock() {
        if let Some(entry) = known.get(path) {
            if entry.product == product && entry.mtime == mtime && entry.len == len {
                return Some(entry.digest.clone());
            }
            (entry.product == product).then(|| entry.clone())
        } else {
            None
        }
    } else {
        None
    };
    // A file that an earlier run of the program read, and that is as it was then, is not read again: a few hundred files are looked at for the first rows of the Sessions card and the
    // Subscriptions page after each start, and each was a read of the whole file (`head_index`).
    let mut read_now = None;
    let digest = head_index::cached(&kept_kind(product), path, || {
        let entry = digest_file_from(product, path, mtime, len, previous.as_ref())?;
        let digest = entry.digest.clone();
        read_now = Some(entry);
        Some(digest)
    })?;
    // What was read now goes on from where it ended when the file grows. What was kept has no running fold: it is held as a file that is read from its first byte when it changes, as
    // one that was never seen is.
    let entry = read_now.or_else(|| {
        Fold::of(product).map(|fold| KnownUsage { product, mtime, len, offset: 0, head_len: 0, head_hash: 0, fold, digest: digest.clone() })
    });
    if let Some(entry) = entry
        && let Ok(mut known) = digests().lock()
    {
        if known.len() >= MOST_KNOWN && !known.contains_key(path) {
            known.clear();
        }
        known.insert(path.to_path_buf(), entry);
    }
    Some(digest)
}

/// Writes down what the files that were read since said, so that the next run of the program has it (`head_index`): the reader of a list of digests calls it when it is done.
pub fn keep_digests() {
    head_index::flush();
}

impl Digest {
    /// What a session used that went on in more than one file: what the file `self` is of used and what an earlier one did, together. The
    /// last thing said is the later file's, and the earlier one's only where the later has none.
    fn and(mut self, earlier: Digest) -> Digest {
        self.usage = match (self.usage, earlier.usage) {
            (Some(mut now), Some(before)) => {
                now.add(before);
                Some(now)
            }
            (now, before) => now.or(before),
        };
        self.models = parts_of(self.models.into_iter().chain(earlier.models).map(|part| (part.model, part.usage)));
        self.recap = self.recap.or(earlier.recap);
        self.cost_nanos = self.cost_nanos.saturating_add(earlier.cost_nanos);
        self
    }
}

/// The longest line of a session's file that is read for its digest, in bytes: a longer one is let go of, unread. The longest line
/// in 2,800 session files of Claude Code and Codex, looked at for this, was 3.8 MiB (a tool's answer with the file it read in
/// it), and what a digest takes from a line (what a message used, and the last thing the agent said) is no more than a model writes
/// in one message, a few hundred KiB. This is twice the longest there is. What is held at once is a line of at most this, whatever
/// the file has in it: a line of 250 MB costs what one of 8 MiB does, where it used to be held whole, once for each file that is read.
const MOST_LINE: usize = 8 << 20;

/// How a line of a file was read (see `next_line`).
#[derive(Debug, PartialEq, Eq)]
enum Next {
    /// The file has no more.
    End,
    /// A line, with its newline, is in the buffer.
    Whole,
    /// The last line of the file, which ended before its newline: it is being written, and is in the buffer.
    Cut,
    /// A line of more than the bound: it was read to its end and let go of, and the buffer is empty.
    Long,
}

/// The next line of `reader` into `line` (emptied first), with its newline, if it is no more than `most` bytes long without it,
/// together with how many bytes of `reader` were consumed by a newline-terminated line (`0` when the line had no newline).
fn next_line_counted(reader: &mut impl BufRead, line: &mut Vec<u8>, most: usize) -> std::io::Result<(Next, u64)> {
    line.clear();
    // The line and its newline are `most + 1` bytes at the most, and a byte more is a line that is longer. This is read with
    // `read_until`, as a line was before, and is as fast.
    let read = reader.by_ref().take(most.saturating_add(1) as u64).read_until(b'\n', line)?;
    if read == 0 {
        return Ok((Next::End, 0));
    }
    if line.last() == Some(&b'\n') {
        return Ok((Next::Whole, read as u64));
    }
    if read <= most {
        return Ok((Next::Cut, 0));
    }
    line.clear();
    let mut total = read as u64;
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            return Ok((Next::Long, 0));
        }
        if let Some(pos) = buf.iter().position(|&byte| byte == b'\n') {
            let step = pos + 1;
            reader.consume(step);
            total = total.saturating_add(step as u64);
            return Ok((Next::Long, total));
        }
        let step = buf.len();
        reader.consume(step);
        total = total.saturating_add(step as u64);
    }
}

#[cfg(any(test, test_support))]
fn next_line(reader: &mut impl BufRead, line: &mut Vec<u8>, most: usize) -> std::io::Result<Next> {
    next_line_counted(reader, line, most).map(|(next, _)| next)
}

/// Folds complete (`\n`-terminated) lines from `reader` into `fold`, returning `(committed_bytes, long_lines_let_go)`.
/// An unterminated last line (`Next::Cut` or `Next::Long` without a newline) neither folds nor advances `committed_bytes`.
fn fold_reader(
    fold: &mut Fold,
    mut reader: impl BufRead,
    most: usize,
    mut head_buf: Option<&mut Vec<u8>>,
) -> Option<(u64, usize)> {
    let (mut line, mut committed, mut let_go) = (Vec::new(), 0u64, 0usize);
    loop {
        match next_line_counted(&mut reader, &mut line, most).ok()? {
            (Next::End, _) | (Next::Cut, _) => break,
            (Next::Whole, step) => {
                crate::os_fs::drop_mark(&mut line);
                if let Some(head) = head_buf.as_deref_mut()
                    && head.len() < HEAD_CHECK
                {
                    let want = (HEAD_CHECK - head.len()).min(line.len());
                    head.extend_from_slice(&line[..want]);
                }
                fold.line(&String::from_utf8_lossy(&line));
                committed = committed.saturating_add(step);
            }
            (Next::Long, 0) => {
                let_go += 1;
                break;
            }
            (Next::Long, step) => {
                let_go += 1;
                committed = committed.saturating_add(step);
            }
        }
    }
    Some((committed, let_go))
}

fn is_zstd_session(product: Product, path: &Path) -> bool {
    product.spec().session.format.is_some_and(SessionFormat::is_zstd)
        || path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.ends_with(".zstd") || n.ends_with(".zst"))
}

/// Reads `path` incrementally from `previous.offset` when the file grew and its head hash still matches, or from byte 0 otherwise.
fn digest_file_from(
    product: Product,
    path: &Path,
    mtime: SystemTime,
    len: u64,
    previous: Option<&KnownUsage>,
) -> Option<KnownUsage> {
    // A log that is held whole to be decoded is let go of unopened when its file (`len`, from the `stat` of the caller) is over the size that every reader of one takes
    // (`MOST_LOG`): it has no digest, as one that cannot be decoded has none.
    if is_zstd_session(product, path) && len > crate::vendors::dsh::MOST_LOG {
        return None;
    }
    let mut file = Counted(open_regular(path)?);
    #[cfg(any(test, test_support))]
    DIGEST_OPENS.with(|opens| opens.set(opens.get().saturating_add(1)));

    if is_zstd_session(product, path) {
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        // A log whose text is over `dsh_history::MOST_TEXT` is let go of whole, as one that cannot be decoded is: it has no digest, and a few kilobytes of Zstandard are not made
        // into hundreds of megabytes to add them up.
        let decoded = crate::acp::dsh_history::decode_bytes_within(&bytes, crate::acp::dsh_history::MOST_TEXT)?;
        let mut fold = Fold::of(product)?;
        let mut head_buf = Vec::with_capacity(HEAD_CHECK);
        let reader = std::io::Cursor::new(decoded.into_bytes());
        let (committed, _) = fold_reader(&mut fold, reader, MOST_LINE, Some(&mut head_buf))?;
        let head_len = head_buf.len();
        let head_hash = head_hash(&head_buf);
        let digest = fold.digest();
        return Some(KnownUsage { product, mtime, len, offset: committed, head_len, head_hash, fold, digest });
    }

    let mut head_buf = Vec::with_capacity(HEAD_CHECK);
    let (mut fold, mut offset) = if let Some(prev) =
        previous.filter(|prev| len > prev.len && prev.offset > 0 && prev.head_len > 0 && prev.offset <= prev.len)
    {
        head_buf.resize(prev.head_len, 0);
        if file.read_exact(&mut head_buf).is_ok()
            && head_hash(&head_buf) == prev.head_hash
            && file.seek(SeekFrom::Start(prev.offset)).is_ok()
        {
            (prev.fold.clone(), prev.offset)
        } else {
            head_buf.clear();
            file.seek(SeekFrom::Start(0)).ok()?;
            (Fold::of(product)?, 0)
        }
    } else {
        (Fold::of(product)?, 0)
    };

    let remaining = len.saturating_sub(offset);
    if remaining > 0 {
        let cap = remaining.clamp(8 * 1024, 256 * 1024) as usize;
        let reader = BufReader::with_capacity(cap, (&mut file).take(remaining));
        let (committed, _) = fold_reader(&mut fold, reader, MOST_LINE, Some(&mut head_buf))?;
        offset = offset.saturating_add(committed);
    }

    let want_head = offset.min(HEAD_CHECK as u64) as usize;
    if head_buf.len() < want_head {
        head_buf.resize(want_head, 0);
        file.seek(SeekFrom::Start(0)).ok()?;
        file.read_exact(&mut head_buf).ok()?;
    }
    let head_len = head_buf.len();
    let head_hash = head_hash(&head_buf);
    let digest = fold.digest();
    Some(KnownUsage { product, mtime, len, offset, head_len, head_hash, fold, digest })
}

/// What the lines of `reader` add up to for an agent, and how many were longer than `most` and let go of. A line that is not UTF-8
/// is read as the text it is with what is not marked (`\u{fffd}`), and a read that fails is none.
#[cfg(any(test, test_support))]
fn digest_lines(product: Product, reader: impl BufRead, most: usize) -> Option<(Digest, usize)> {
    let mut fold = Fold::of(product)?;
    let (_, let_go) = fold_reader(&mut fold, reader, most, None)?;
    Some((fold.digest(), let_go))
}

/// A file read from byte 0 a line at a time, each handed to what makes a digest of the lines of an agent.
#[cfg(any(test, test_support))]
fn digest_file(product: Product, path: &Path) -> Option<Digest> {
    let mut file = Counted(open_regular(path)?);
    #[cfg(any(test, test_support))]
    DIGEST_OPENS.with(|opens| opens.set(opens.get().saturating_add(1)));
    if is_zstd_session(product, path) {
        // The same bounds as `digest_file_from`, which this is the plain way to read what that reads by pieces: the file's size first, and what it decodes to.
        if file.0.metadata().ok()?.len() > crate::vendors::dsh::MOST_LOG {
            return None;
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).ok()?;
        let decoded = crate::acp::dsh_history::decode_bytes_within(&bytes, crate::acp::dsh_history::MOST_TEXT)?;
        return digest_lines(product, std::io::Cursor::new(decoded.into_bytes()), MOST_LINE).map(|(digest, _)| digest);
    }
    let reader = BufReader::with_capacity(256 * 1024, file);
    digest_lines(product, reader, MOST_LINE).map(|(digest, _)| digest)
}

/// How an agent's session file is written (`VendorSpec::session.format`): a card says which, and what reads a file (`Fold`, `everywhere::read_head`,
/// `tail::said_in`) asks the format and never the agent. pi writes what omp writes (pi is where omp comes from).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionFormat {
    Claude,
    Codex,
    Omp,
    Dsh,
}

impl SessionFormat {
    /// Whether a file of this format is Zstandard, whatever its name says (dsh's `session.v3.jsonl.zstd`): it is decoded whole before it is read by lines, and the files of every other format are read as they are.
    pub const fn is_zstd(self) -> bool {
        matches!(self, SessionFormat::Dsh)
    }
}

/// What each agent's lines add up to, kept across incremental reads of a growing session file.
#[derive(Clone)]
enum Fold {
    Claude(ClaudeFold),
    Codex(CodexFold),
    Omp(crate::vendors::omp::OmpFold),
    Dsh(crate::vendors::dsh::DshFold),
}

impl Fold {
    /// None for an agent that has no file to read (Cursor Agent, OpenCode, Gemini CLI). Claude, Codex, omp, pi, and dsh
    /// fold through their stateful line accumulators.
    fn of(product: Product) -> Option<Fold> {
        Some(match product.spec().session.format? {
            SessionFormat::Claude => Fold::Claude(ClaudeFold::default()),
            SessionFormat::Codex => Fold::Codex(CodexFold::default()),
            SessionFormat::Omp => Fold::Omp(crate::vendors::omp::OmpFold::default()),
            SessionFormat::Dsh => Fold::Dsh(crate::vendors::dsh::DshFold::default()),
        })
    }

    fn line(&mut self, text: &str) {
        match self {
            Fold::Claude(fold) => fold.line(text),
            Fold::Codex(fold) => fold.line(text),
            Fold::Omp(fold) => fold.fold_line(text),
            Fold::Dsh(fold) => fold.line(text),
        }
    }

    fn digest(&self) -> Digest {
        let (usage, models, recap, cost_nanos) = match self {
            Fold::Claude(fold) => {
                let (usage, models, recap) = fold.snapshot();
                (usage, models, recap, 0)
            }
            Fold::Codex(fold) => {
                let (usage, models, recap) = fold.snapshot();
                (usage, models, recap, 0)
            }
            Fold::Omp(fold) => fold.snapshot(),
            Fold::Dsh(fold) => fold.snapshot(),
        };
        let usage = usage.filter(|usage| usage.total() > 0 || usage.cached > 0);
        let models = if usage.is_some() { models } else { Vec::new() };
        let cost_nanos = if usage.is_some() { cost_nanos } else { 0 };
        Digest { usage, models, recap: recap.and_then(|said| recap_of(&said)), cost_nanos }
    }
}

#[derive(Clone, Default)]
struct ClaudeFold {
    by_message: HashMap<String, (Option<usize>, Usage)>,
    models: Vec<String>,
    said: Option<String>,
}

impl ClaudeFold {
    fn line(&mut self, text: &str) {
        if !text.contains("\"usage\"") {
            return;
        }
        let Ok(line) = serde_json::from_str::<Value>(text) else { return };
        if line.get("type").and_then(Value::as_str) != Some("assistant") {
            return;
        }
        let Some(message) = line.get("message") else { return };
        let Some(usage) = message.get("usage") else { return };
        let key = [message.get("id"), line.get("requestId"), line.get("uuid")]
            .into_iter()
            .flatten()
            .find_map(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let used = claude_used(usage);
        let model = message.get("model").and_then(Value::as_str).and_then(model_named).map(|model| {
            self.models.iter().position(|known| known == model).unwrap_or_else(|| {
                self.models.push(model.to_string());
                self.models.len() - 1
            })
        });
        if key.is_empty() {
            self.by_message.insert(format!("line-{}", self.by_message.len()), (model, used));
        } else {
            self.by_message.insert(key, (model, used));
        }
        if line.get("isSidechain").and_then(Value::as_bool) != Some(true)
            && let Some(words) = message.get("content").and_then(last_words)
        {
            self.said = Some(words);
        }
    }

    fn snapshot(&self) -> (Option<Usage>, Vec<ByModel>, Option<String>) {
        let mut by_model = vec![Usage::default(); self.models.len() + 1];
        let mut all = Usage::default();
        for (model, used) in self.by_message.values() {
            all.add(*used);
            by_model[model.unwrap_or(self.models.len())].add(*used);
        }
        let models = parts_of(self.models.iter().cloned().map(Some).chain([None]).zip(by_model));
        (Some(all), models, self.said.clone())
    }
}

#[derive(Clone, Default)]
struct CodexFold {
    total: Option<Usage>,
    model: Option<String>,
    parts: Vec<ByModel>,
    said: Option<String>,
}

impl CodexFold {
    fn line(&mut self, text: &str) {
        if text.contains("\"total_token_usage\"") {
            self.counted(text);
        } else if text.contains("\"agent_message\"")
            && let Ok(line) = serde_json::from_str::<Value>(text)
            && let Some(payload) = line.get("payload")
            && payload.get("type").and_then(Value::as_str) == Some("agent_message")
            && let Some(words) = payload.get("message").and_then(Value::as_str).filter(|words| !words.trim().is_empty())
        {
            self.said = Some(words.to_string());
        } else if text.contains("\"turn_context\"")
            && let Ok(line) = serde_json::from_str::<Value>(text)
            && line.get("type").and_then(Value::as_str) == Some("turn_context")
        {
            self.model = line
                .get("payload")
                .and_then(|payload| payload.get("model"))
                .and_then(Value::as_str)
                .and_then(model_named)
                .map(str::to_string);
        }
    }

    fn counted(&mut self, text: &str) {
        let Ok(line) = serde_json::from_str::<Value>(text) else { return };
        let Some(total) = line.get("payload").and_then(|payload| payload.get("info")).and_then(|info| info.get("total_token_usage")) else {
            return;
        };
        let cached = count(total, "cached_input_tokens");
        let now = Usage { fresh: count(total, "input_tokens").saturating_sub(cached), out: count(total, "output_tokens"), cached, ..Default::default() };
        let before = self.total.unwrap_or_default();
        let grew = now.fresh >= before.fresh && now.out >= before.out && now.cached >= before.cached;
        let added = if grew {
            Usage { fresh: now.fresh - before.fresh, out: now.out - before.out, cached: now.cached - before.cached, ..Default::default() }
        } else {
            self.parts.clear();
            now
        };
        self.total = Some(now);
        if added.total() > 0 || added.cached > 0 {
            add_part(&mut self.parts, self.model.clone(), added);
        }
    }

    fn snapshot(&self) -> (Option<Usage>, Vec<ByModel>, Option<String>) {
        let models = parts_of(self.parts.iter().map(|part| (part.model.clone(), part.usage)));
        (self.total, models, self.said.clone())
    }
}

/// The model that a message or a turn says it is of, or none: Claude Code writes `<synthetic>` for a message that it made up itself
/// (an error that it shows as the agent's), and that is no model.
pub fn model_named(said: &str) -> Option<&str> {
    let said = said.trim();
    (!said.is_empty() && !said.starts_with('<')).then_some(said)
}

/// What a model used, put to the part of it that there is (the models that are the same are one part).
pub fn add_part(parts: &mut Vec<ByModel>, model: Option<String>, usage: Usage) {
    match parts.iter_mut().find(|part| part.model == model) {
        Some(part) => part.usage.add(usage),
        None => parts.push(ByModel { model, usage }),
    }
}

/// What each model used as the parts of a session: a model that used nothing is not one, and the order is by the models' names with
/// what no model was said for last, the same wherever the session is read, so that two reads of one file are equal.
pub fn parts_of(tally: impl IntoIterator<Item = (Option<String>, Usage)>) -> Vec<ByModel> {
    let mut parts = Vec::new();
    for (model, usage) in tally {
        if usage.total() > 0 || usage.cached > 0 {
            add_part(&mut parts, model, usage);
        }
    }
    parts.sort_by(|a, b| a.model.is_none().cmp(&b.model.is_none()).then_with(|| a.model.cmp(&b.model)));
    parts
}

/// The number that a key of an object holds.
pub fn count(object: &Value, key: &str) -> u64 {
    object.get(key).and_then(Value::as_u64).unwrap_or(0)
}

/// What the `usage` of one Claude message says it used. What was written to the cache counts as given (`fresh`), as it always has, and
/// when the message says how long each write is kept (`cache_creation`: `ephemeral_5m_input_tokens` and `ephemeral_1h_input_tokens`) the
/// two are also counted apart, for they are priced apart. The single count `cache_creation_input_tokens` is all that an older file has,
/// and a write that the split does not account for is left unsplit.
pub fn claude_used(usage: &Value) -> Usage {
    let kept = usage.get("cache_creation");
    let five = kept.map_or(0, |kept| count(kept, "ephemeral_5m_input_tokens"));
    let hour = kept.map_or(0, |kept| count(kept, "ephemeral_1h_input_tokens"));
    // The larger of the two ways of saying it, so that a part of the writes is never more than the writes.
    let written = count(usage, "cache_creation_input_tokens").max(five.saturating_add(hour));
    Usage {
        fresh: count(usage, "input_tokens").saturating_add(written),
        out: count(usage, "output_tokens"),
        cached: count(usage, "cache_read_input_tokens"),
        wrote_5m: five,
        wrote_1h: hour,
    }
}

// ---- what the agents used lately ----------------------------------------------

/// What was used, by each agent: so that each can be priced as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Kinds {
    pub claude: Usage,
    pub codex: Usage,
    pub omp: Usage,
    pub pi: Usage,
    pub cursor: Usage,
    pub opencode: Usage,
    pub gemini: Usage,
    pub dsh: Usage,
    /// Recorded dollar cost of omp sessions in nanodollars when present in the session files (`message.usage.cost.total`).
    pub omp_cost_nanos: u64,
    /// Recorded dollar cost of pi sessions in nanodollars when present in the session files (`message.usage.cost.total`).
    pub pi_cost_nanos: u64,
    /// Recorded dollar cost of Cursor Agent sessions in nanodollars when reported (`usage_update`).
    pub cursor_cost_nanos: u64,
    /// Recorded dollar cost of OpenCode sessions in nanodollars when reported (`usage_update`).
    pub opencode_cost_nanos: u64,
    /// Recorded dollar cost of Gemini CLI sessions in nanodollars when reported (`usage_update`).
    pub gemini_cost_nanos: u64,
    /// Recorded dollar cost of dsh sessions in nanodollars when reported (`usage_update` or `.dsh/sessions`).
    pub dsh_cost_nanos: u64,
    /// What an agent that has no field above used (a card that was added after these), and the cost it recorded: it is counted in `total` and
    /// `cost`, so no agent's use is ever lost for want of a field.
    pub other: Usage,
    pub other_cost_nanos: u64,
}

impl Kinds {
    #[cfg(any(test, test_support))]
    fn add(&mut self, product: Product, usage: Usage) {
        self.add_cost(product, usage, 0);
    }

    fn add_cost(&mut self, product: Product, usage: Usage, cost_nanos: u64) {
        match product {
            Product::Claude => self.claude.add(usage),
            Product::Codex => self.codex.add(usage),
            Product::Omp => {
                self.omp.add(usage);
                self.omp_cost_nanos = self.omp_cost_nanos.saturating_add(cost_nanos);
            }
            Product::Pi => {
                self.pi.add(usage);
                self.pi_cost_nanos = self.pi_cost_nanos.saturating_add(cost_nanos);
            }
            Product::Cursor => {
                self.cursor.add(usage);
                self.cursor_cost_nanos = self.cursor_cost_nanos.saturating_add(cost_nanos);
            }
            Product::OpenCode => {
                self.opencode.add(usage);
                self.opencode_cost_nanos = self.opencode_cost_nanos.saturating_add(cost_nanos);
            }
            Product::Gemini => {
                self.gemini.add(usage);
                self.gemini_cost_nanos = self.gemini_cost_nanos.saturating_add(cost_nanos);
            }
            Product::Dsh => {
                self.dsh.add(usage);
                self.dsh_cost_nanos = self.dsh_cost_nanos.saturating_add(cost_nanos);
            }
            _ => {
                self.other.add(usage);
                self.other_cost_nanos = self.other_cost_nanos.saturating_add(cost_nanos);
            }
        }
    }

    /// The tokens that were used, of all of them (what a session is said to cost).
    pub fn total(&self) -> u64 {
        [
            self.claude,
            self.codex,
            self.omp,
            self.pi,
            self.cursor,
            self.opencode,
            self.gemini,
            self.dsh,
            self.other,
        ]
        .iter()
        .fold(0, |sum, usage| sum.saturating_add(usage.total()))
    }

    /// What it came to in money, with the prices that were given: for Claude Code, Codex and omp/pi, in that
    /// order. When omp or pi session files recorded non-zero `cost.total` dollar amounts, that recorded dollar sum
    /// is used; when they are zero or absent, omp and pi fall back to `prices[2]`.
    pub fn cost(&self, prices: [Option<crate::config::Price>; 3]) -> Option<f64> {
        let mut sum = 0.0;
        let mut any = false;
        for (usage, price, recorded_nanos) in [
            (self.claude, prices[0], 0),
            (self.codex, prices[1], 0),
            (self.omp, prices[2], self.omp_cost_nanos),
            (self.pi, prices[2], self.pi_cost_nanos),
        ] {
            if usage.total() == 0 && usage.cached == 0 && recorded_nanos == 0 {
                continue;
            }
            if recorded_nanos > 0 {
                sum += recorded_nanos as f64 / 1_000_000_000.0;
            } else {
                let price = price?;
                sum += (usage.fresh as f64 * price.fresh + usage.out as f64 * price.out + usage.cached as f64 * price.cached)
                    / 1_000_000.0;
            }
            any = true;
        }
        for recorded_nanos in [
            self.cursor_cost_nanos,
            self.opencode_cost_nanos,
            self.gemini_cost_nanos,
            self.dsh_cost_nanos,
            self.other_cost_nanos,
        ] {
            if recorded_nanos > 0 {
                sum += recorded_nanos as f64 / 1_000_000_000.0;
                any = true;
            }
        }
        any.then_some(sum)
    }
}

/// A session that was read for what it used, with the project it was in.
#[derive(Clone, Debug)]
pub struct Used {
    pub product: Product,
    pub root: PathBuf,
    /// When it was last at work: the day it is counted on.
    pub at: SystemTime,
    pub usage: Usage,
    /// What each model of it used (see `Digest::models`); what these do not add up to is "other".
    pub models: Vec<ByModel>,
    /// Recorded dollar cost of the session in nanodollars when present in the session file (`message.usage.cost.total`).
    pub cost_nanos: u64,
}

/// What the agents used in each of the last days, and in each project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Spend {
    /// What day it is on the clock of this computer, counted from the first of January 1970.
    pub today: i64,
    /// Today first.
    pub days: Vec<Kinds>,
    /// Each project that had any, the one that used most first.
    pub projects: Vec<(PathBuf, Kinds)>,
    /// What each model used in all the days, the one that used most first; what no model was said for is last of those that tie.
    pub models: Vec<ByModel>,
    /// How many sessions it is of.
    pub sessions: usize,
    /// The first day, counted as `today` is, that what is told is whole from, when a cap on what is kept left out the days before it and some of those are days that are told of (`counted_from`).
    /// None where nothing that is told of was left out.
    pub from: Option<i64>,
}

impl Spend {
    /// Notes that what is told is whole from `day` on, when a day of the days told of comes before it. A day that is no later than the first of them leaves nothing out of what is told, and a day after
    /// today is today: the days that are told of are whole from the last of them at the soonest.
    pub fn counted_from(&mut self, day: Option<i64>) {
        let first = self.today - self.days.len() as i64 + 1;
        self.from = day.filter(|day| !self.days.is_empty() && *day > first).map(|day| day.min(self.today));
    }

    /// The day of the week of the day `ago` days back, from 0 for Sunday.
    pub fn weekday(&self, ago: usize) -> usize {
        // The first of January 1970 was a Thursday.
        (self.today - ago as i64 + 4).rem_euclid(7) as usize
    }

    pub fn today(&self) -> Kinds {
        self.days.first().copied().unwrap_or_default()
    }

    /// All the days.
    pub fn all(&self) -> Kinds {
        let mut all = Kinds::default();
        for day in &self.days {
            all.claude.add(day.claude);
            all.codex.add(day.codex);
            all.omp.add(day.omp);
            all.pi.add(day.pi);
            all.cursor.add(day.cursor);
            all.opencode.add(day.opencode);
            all.gemini.add(day.gemini);
            all.dsh.add(day.dsh);
            all.omp_cost_nanos = all.omp_cost_nanos.saturating_add(day.omp_cost_nanos);
            all.pi_cost_nanos = all.pi_cost_nanos.saturating_add(day.pi_cost_nanos);
            all.cursor_cost_nanos = all.cursor_cost_nanos.saturating_add(day.cursor_cost_nanos);
            all.opencode_cost_nanos = all.opencode_cost_nanos.saturating_add(day.opencode_cost_nanos);
            all.gemini_cost_nanos = all.gemini_cost_nanos.saturating_add(day.gemini_cost_nanos);
            all.dsh_cost_nanos = all.dsh_cost_nanos.saturating_add(day.dsh_cost_nanos);
        }
        all
    }
}

/// What these sessions used in each of the last `days` days, and in each project. A session is counted
/// on the day it was last at work (a file says when it was written to, not how it was spread over
/// days), and those older than the days are left out. `offset` is how many seconds the clock of this
/// computer is ahead of UTC: a day is one on that clock.
pub fn spend(rows: &[Used], now: SystemTime, offset: i64, days: usize) -> Spend {
    let day_of = |at: SystemTime| -> i64 {
        // The clock holds plain 64-bit seconds, and a file system that does too can be set to any of them. The seconds are held to what an
        // `i64` says and the offset is added with saturation, so a time at the edge is one far day and not a wrap: one ahead is today, as
        // a clock a little ahead is, and one far behind is left out (b165).
        let secs = match at.duration_since(UNIX_EPOCH) {
            Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
            Err(before) => i64::try_from(before.duration().as_secs()).map_or(i64::MIN, |secs| -secs),
        };
        secs.saturating_add(offset).div_euclid(86_400)
    };
    let today = day_of(now);
    let mut out = Spend { today, days: vec![Kinds::default(); days], ..Spend::default() };
    let mut by_project: Vec<(PathBuf, Kinds)> = Vec::new();
    let mut by_model: Vec<ByModel> = Vec::new();
    for row in rows {
        // A clock that is a little ahead of this one is today.
        let ago = (today - day_of(row.at)).max(0) as usize;
        if ago >= days {
            continue;
        }
        out.sessions += 1;
        out.days[ago].add_cost(row.product, row.usage, row.cost_nanos);
        // What the models of the session do not add up to is what no model was said for (all of it, for a computer that does not tell
        // them): it is other, and is not lost, and is not given to a model.
        let mut told = Usage::default();
        for part in &row.models {
            told.add(part.usage);
            add_part(&mut by_model, part.model.clone(), part.usage);
        }
        let rest = Usage {
            fresh: row.usage.fresh.saturating_sub(told.fresh),
            out: row.usage.out.saturating_sub(told.out),
            cached: row.usage.cached.saturating_sub(told.cached),
            wrote_5m: row.usage.wrote_5m.saturating_sub(told.wrote_5m),
            wrote_1h: row.usage.wrote_1h.saturating_sub(told.wrote_1h),
        };
        if rest.total() > 0 || rest.cached > 0 {
            // An agent that says what it has when it is asked (`asked`) does not tell its models: its own name is what is shown for them.
            let fallback = row.product.spec().asked_sessions.is_some().then(|| row.product.name().to_string());
            add_part(&mut by_model, fallback, rest);
        }
        match by_project.iter_mut().find(|(root, _)| *root == row.root) {
            Some((_, kinds)) => kinds.add_cost(row.product, row.usage, row.cost_nanos),
            None => {
                let mut kinds = Kinds::default();
                kinds.add_cost(row.product, row.usage, row.cost_nanos);
                by_project.push((row.root.clone(), kinds));
            }
        }
    }
    by_project.retain(|(_, kinds)| kinds.total() > 0);
    by_project.sort_by(|a, b| b.1.total().cmp(&a.1.total()).then_with(|| a.0.cmp(&b.0)));
    out.projects = by_project;
    // A model that only read the cache used no tokens that the card counts, and is no row.
    by_model.retain(|part| part.usage.total() > 0);
    by_model.sort_by(|a, b| {
        b.usage.total().cmp(&a.usage.total()).then_with(|| a.model.is_none().cmp(&b.model.is_none())).then_with(|| a.model.cmp(&b.model))
    });
    out.models = by_model;
    out
}

// How many seconds the clock of this computer is ahead of UTC at a moment: `os_time::utc_offset`, which asks each system its own way.
pub use crate::os_time::utc_offset;

/// The words in the parts of a message that are words, the last of them: the
/// parts are `{"type": "text", "text": …}`, or `output_text` in Codex.
pub fn last_words(content: &Value) -> Option<String> {
    match content {
        Value::String(text) => Some(text.clone()),
        Value::Array(parts) => parts
            .iter()
            .filter(|part| matches!(part.get("type").and_then(Value::as_str), Some("text" | "output_text")))
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .rfind(|text| !text.trim().is_empty())
            .map(str::to_string),
        _ => None,
    }
}

/// A line to tell how a session ended by, out of the last thing the agent said:
/// its first sentence. A heading or a bullet or a fence is not words.
pub fn recap_of(said: &str) -> Option<String> {
    // A heading says what the words under it are about, not what was done: the first words that are not one, if there are any. Which line
    // of an answer is its first is `facts::plain_lines`' to say (b717), as it is for the head and the rail: a table, a fence and a rule say none.
    let under_headings: Vec<&str> = said.lines().filter(|line| !line.trim_start().starts_with('#')).collect();
    let line = crate::facts::plain_lines(&under_headings.join("\n")).next().or_else(|| crate::facts::plain_lines(said).next())?;
    // To the end of the first sentence, when it is not too short to be one.
    let mut end = line.len();
    for (at, ch) in line.char_indices() {
        if matches!(ch, '.' | '!' | '?') && at >= 12 && line[at + ch.len_utf8()..].starts_with(' ') {
            end = at + ch.len_utf8();
            break;
        }
    }
    let sentence = line[..end].trim_end_matches([':', ' ']);
    Some(shorten(sentence, RECAP))
}

// ---- what they do alike ----------------------------------------------------

/// Whether a folder that a session says it was in is the project's, or in it.
/// The agents say it as the program saw it: through a link or not, so what the
/// link leads to is the project's as well.
pub fn within(roots: &[PathBuf], cwd: &Path) -> bool {
    within_by(roots, cwd, real_place, crate::projects::infer_copy_root)
}

/// `within`, with the two questions that it puts to the disk given (where a folder really is, and which project a folder is a copy of), so that a test can see which of
/// them are asked and for which folder.
fn within_by(
    roots: &[PathBuf],
    cwd: &Path,
    real: impl FnOnce(&Path) -> Option<PathBuf>,
    copy_of: impl FnOnce(&Path) -> Option<(PathBuf, PathBuf)>,
) -> bool {
    // `starts_with` reads names and not the disk: `/proj/../../etc` begins with `/proj` and is not in it. A folder that climbs
    // out of where it begins is not any place that is said.
    let Some(cwd) = collapsed(cwd) else { return false };
    // What the words do not say is asked of the disk (where the folder really is, and whose copy it is, which looks into it for the project's own folder): not for a folder
    // that names a share or a device, which is in the project by its words or not at all (b2834).
    roots.iter().any(|root| crate::os_fs::is_within(&cwd, root))
        || (!names_a_share_or_device(&cwd)
            && (real(&cwd).is_some_and(|real| roots.iter().any(|root| crate::os_fs::is_within(&real, root)))
                || copy_of(&cwd).is_some_and(|(proj, _)| roots.iter().any(|root| crate::projects::same_folder(root, &proj)))))
}

/// Where a folder that a session or a project names really is, as the system tells it: None where the system cannot tell, and for a folder that names a share or a device
/// of Windows (see `names_a_share_or_device`), which the system is not asked of. Making a path real is a question that goes to the network for `\\host\share\x`, so a
/// list that was drawn waited for the computer that a stored folder named, and a session file that says `\\host\share` would have made this one ask a computer of the
/// file's choosing. Such a folder is read as it is spelled, the way a folder is that is gone; the other readers of paths that come from outside leave a share alone as well (b2830).
pub fn real_place(path: &Path) -> Option<PathBuf> {
    real_place_by(path, |path| crate::os_fs::canonical(path))
}

/// `real_place`, with the question to the system given, so that a test can see whether it is asked.
fn real_place_by(path: &Path, canonical: impl FnOnce(&Path) -> std::io::Result<PathBuf>) -> Option<PathBuf> {
    if names_a_share_or_device(path) {
        return None;
    }
    canonical(path).ok()
}

/// Whether a path names a share or a device of Windows: it begins with two separators of either kind (`\\host\share\x`, `//host/share/x`, `\\?\UNC\host\share\x`, `\\.\pipe\x`,
/// `\\?\C:\x`). A path of Unix may begin with two slashes, and is as it was.
fn names_a_share_or_device(path: &Path) -> bool {
    cfg!(windows) && matches!(path.as_os_str().as_encoded_bytes(), [b'/' | b'\\', b'/' | b'\\', ..])
}

/// A path with its `.` and `..` read out, without asking the disk: `/proj/a/../b` is `/proj/b`. None where it climbs out of
/// where it begins (`/proj/../..`, `a/../..`): it says no place.
pub fn collapsed(path: &Path) -> Option<PathBuf> {
    use std::path::Component;
    let mut out = PathBuf::new();
    let mut depth = 0_usize;
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                depth = depth.checked_sub(1)?;
                out.pop();
            }
            Component::Normal(name) => {
                out.push(name);
                depth += 1;
            }
            other => out.push(other.as_os_str()),
        }
    }
    Some(out)
}

/// The first lines of a file, as many as are in its first `limit` bytes: a line that is
/// cut off by the end of that part is not one.
pub fn head_lines(path: &Path, limit: u64) -> Option<Vec<String>> {
    let file = open_regular(path)?;
    let mut reader = BufReader::new(file.take(limit));
    let mut lines = Vec::new();
    loop {
        let mut line = Vec::new();
        let read = reader.read_until(b'\n', &mut line).ok()?;
        crate::os_fs::drop_mark(&mut line);
        if read == 0 || line.last() != Some(&b'\n') || lines.len() >= MOST_HEAD_LINES {
            break;
        }
        lines.push(String::from_utf8_lossy(&line).into_owned());
    }
    Some(lines)
}

/// How much of the end of a file is read for the lines that name a session (`tail_lines`): Claude Code writes them again near the end of its file,
/// so the last of them stands there, past the head of a file that is long.
pub const TAIL: u64 = 64 * 1024;

/// The last lines of a file that goes on past `after` bytes: the ones in its last `window` bytes. None for a file that ends within `after`, whose lines
/// `head_lines` has given all, and for one that cannot be read. The first line of the window may be the end of a longer line, so it is let go of
/// unless the window begins where the file does. A last line that has no end is kept: a line of JSON is the same line with or without its end, and
/// one that is cut short is not JSON, which is for the reader of the line to tell.
pub fn tail_lines(path: &Path, after: u64, window: u64) -> Option<Vec<String>> {
    let mut file = open_regular(path)?;
    let len = file.metadata().ok()?.len();
    if len <= after {
        return None;
    }
    let start = len.saturating_sub(window);
    file.seek(SeekFrom::Start(start)).ok()?;
    // One byte more than was counted would be a file that grew while it was read: it is not waited for.
    let mut reader = BufReader::new(file.take(len - start));
    let mut lines = Vec::new();
    let mut cut = start > 0;
    loop {
        let mut line = Vec::new();
        if reader.read_until(b'\n', &mut line).ok()? == 0 {
            break;
        }
        if std::mem::take(&mut cut) {
            continue;
        }
        crate::os_fs::drop_mark(&mut line);
        lines.push(String::from_utf8_lossy(&line).into_owned());
    }
    Some(lines)
}

#[cfg(any(test, test_support))]
thread_local! {
    /// What the listings said of a folder that they could not list, as the person is told it: the tests read it here.
    pub static UNLISTED: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What the log has been told of folders that could not be listed, so that a listing that runs every few seconds says each thing once.
static TOLD: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// A folder of sessions that is there and cannot be listed (it is shut, or it is a file) is a list that is empty for a reason: the reason goes
/// to the log in the person's words (`io_words`), so that it is not told as having no sessions. A folder that is not there is an agent that was
/// never used, and says nothing; a folder that is under a file is not there either, but Windows says only that (`NotFound`, as for a folder that
/// was never made) where a Unix says `Not a directory`, so the file above it is looked for, and the folder is told as a Unix tells it.
pub fn unlisted(what: &str, dir: &Path, error: &std::io::Error) {
    let not_there = error.kind() == std::io::ErrorKind::NotFound;
    let under_a_file = not_there && crate::io_words::through_a_file(dir);
    if not_there && !under_a_file {
        return;
    }
    // Told as a Unix tells it, whichever system said it.
    let not_a_folder = std::io::Error::from(std::io::ErrorKind::NotADirectory);
    let error = if under_a_file { &not_a_folder } else { error };
    let words = crate::io_words::cannot("list", format!("the sessions of {what} in {}", dir.display()), error);
    #[cfg(any(test, test_support))]
    UNLISTED.with(|said| said.borrow_mut().push(words.clone()));
    {
        let mut told = TOLD.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !told.contains(&words) && told.len() < 64 {
            crate::host::warn(module_path!(), format_args!("{words}"));
            told.push(words);
        }
    }
}

/// The most lines that `head_lines` keeps. A head of 16 MiB (`HEAD_OF_ONE`) that is all newlines is sixteen million strings, some 650 MB,
/// for a file of 16 MiB; the lines a head reader can use (a header that has a folder in it, a message that has words in it) are longer
/// than forty bytes, so that no head that is a session has more of them than this.
const MOST_HEAD_LINES: usize = 200_000;

/// A small file, whole; a big one is none.
pub fn read_small(path: &Path) -> Option<String> {
    let mut text = String::new();
    open_regular(path)?.take(64 * 1024).read_to_string(&mut text).ok()?;
    crate::os_fs::drop_text_mark(&mut text);
    Some(text)
}

/// A line to tell a session by, out of what the user asked first: its first
/// line of words. What the agents put in the place of words (what a command
/// said, what the program of an editor added, a reminder) is not a title, and
/// nor is the note of the person's standing instructions that Cursio puts before
/// their words as a block of its own (`acp::begins_with_the_note`): `asked` goes on
/// to the block of their words.
pub fn title_of(text: &str) -> Option<String> {
    // An escape sequence is taken out whole, with what it carries (a colour, a title of the window): its tail is no word of a title, and what a colour stood in front of is where the line begins.
    let text = crate::escapes::without_escapes(text);
    // A message that the app or the editor extension of Codex put its context before is titled by what was typed after the context.
    let text: &str = typed_request::typed_request(&text).unwrap_or(&*text);
    // The note and the words of one message that an agent tells as ONE text are titled by the words after the note's last line (`acp::after_the_note`); a note with no words after it has no title.
    // A text may hold the note many times over, so the notes are taken off one after the other here and not by a call for each, which would hold a frame of the stack for each.
    let mut rest: &str = text;
    let mut line = first_line(rest)?;
    while crate::acp::begins_with_the_note(line) {
        rest = crate::acp::after_the_note(rest)?;
        line = first_line(rest)?;
    }
    // A prompt that another agent sent has its mark in front of its words (`control::tagged`), and a helper's session begins with one: it is titled by what it asked and not by who asked it,
    // as a saved Thread is (`chat::thread_file`). Only the mark that Cursio makes is taken off, and only at the front: a person's words that look like one are words.
    if let Some(sender) = crate::control::untagged(rest.trim_start()) {
        line = first_line(sender.words)?;
    }
    let machine_made = line.starts_with('<')
        || line.starts_with("Caveat:")
        || line.starts_with("[Request interrupted")
        || line.starts_with("# AGENTS.md")
        || line.starts_with("AGENTS.md instructions");
    if machine_made {
        return None;
    }
    let squeezed = words_of(line);
    if squeezed.is_empty() {
        return None;
    }
    Some(shorten(&squeezed, TITLE))
}

/// The first line of `text` that has anything in it, with the white space at its ends taken off.
fn first_line(text: &str) -> Option<&str> {
    text.lines().map(str::trim).find(|line| !line.is_empty())
}

/// A name that a person or an agent gave a session, as one line of words, cut as a title is. It is not turned away for how it begins, as
/// `title_of` turns away a line that a program made: what a command or an editor said is not a name that someone chose. Only the note of the
/// person's standing instructions is turned away (`acp::begins_with_the_note`): an agent that names a session by what it was first told has
/// no word of the person's in it. None where there are no words in it.
pub fn name_of(name: &str) -> Option<String> {
    let name = crate::escapes::without_escapes(name);
    // An agent that names a session by its first words names the session of a helper by the mark that another agent put in front of them (`control::tagged`): the name is what was asked.
    let name: &str = crate::control::untagged(name.trim_start()).map_or(&*name, |sender| sender.words);
    let words = words_of(name);
    if words.is_empty() || crate::acp::begins_with_the_note(&words) {
        return None;
    }
    Some(shorten(&words, TITLE))
}

/// Whether `text` is the whole of what Claude Code writes into its session where the person stopped it: `[Request interrupted by user]`, and
/// `[Request interrupted by user for tool use]` where the stop came while a tool was asked about. It is a line of the session that nobody typed,
/// and a replay of the session says it as a message of the person, so what shows a session's messages leaves it out (`acp::transcript`) as
/// `title_of` does not take it for a title. Only the whole text is one: a message that has these words in a longer sentence is a message.
pub fn is_stop_marker(text: &str) -> bool {
    matches!(text.trim(), "[Request interrupted by user]" | "[Request interrupted by user for tool use]")
}

/// The words of a line, one space between them: what is not a word is what parts them. Control characters are not (a title is
/// shown in cards and menus, and an escape in one could act on a terminal that shows it), and nor are the marks that turn text
/// round (a title that reads backwards under a name that does not).
fn words_of(line: &str) -> String {
    let apart = |c: char| {
        c.is_whitespace()
            || c.is_control()
            || matches!(c, '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    line.split(apart).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

fn shorten(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    let mut cut = crate::graphemes::head(text, most.saturating_sub(1)).to_string();
    cut.truncate(cut.trim_end().len());
    cut.push('\u{2026}');
    cut
}

#[cfg(test)]
mod fuzz;
#[cfg(test)]
mod text_tests;
// It prices what it reads with `crate::pricing`, which is the window's (`#[cfg(feature = "gui")]` in `main.rs`): in the headless test build the
// import does not resolve (E0432 in the Linux job of CI).
#[cfg(all(test, feature = "gui"))]
mod cache_write_reading_tests;
// What a dsh superagent's worker sessions are to the Sessions panel (b1859).
#[cfg(test)]
mod worker_sessions_tests;
// Where a folder that a session names is asked for, and the folders that are not (b2834): `running` is the window's, so the test of its folders is too.
#[cfg(test)]
mod real_place_tests;
#[cfg(all(test, feature = "gui"))]
mod real_place_running_tests;
// What a helper's session is called by, where its first prompt came from another agent with the mark of its sender in front.
#[cfg(test)]
mod sender_title_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_that_climbs_out_of_the_project_by_dots_is_not_in_it() {
        let roots = vec![PathBuf::from("/proj")];
        for inside in ["/proj", "/proj/src", "/proj/a/../src", "/proj/./src", "/proj/src/.."] {
            assert!(within(&roots, Path::new(inside)), "{inside}");
        }
        for outside in ["/proj/../../etc", "/proj/../other", "/proj/src/../../..", "/other", "/proj/../.."] {
            assert!(!within(&roots, Path::new(outside)), "{outside}");
        }
        // The dots are read out without the disk: what climbs out of where it begins says no place.
        assert_eq!(collapsed(Path::new("/a/./b/../c")), Some(PathBuf::from("/a/c")));
        assert_eq!(collapsed(Path::new("/../a")), None);
        assert_eq!(collapsed(Path::new("a/../..")), None);
        assert_eq!(collapsed(Path::new("a/b/..")), Some(PathBuf::from("a")));
    }
    use std::io::Write;

    #[test]
    fn a_session_is_named_under_the_agent_and_the_id_it_wrote() {
        assert_eq!(name_key(Product::Claude, "5f2c-1"), "claude:5f2c-1");
        assert_eq!(name_key(Product::Codex, "5f2c-1"), "codex:5f2c-1");
        assert_eq!(name_key(Product::Omp, "x_9"), "omp:x_9");
        assert_eq!(name_key(Product::Pi, "x_9"), "pi:x_9");
        // The same id of two agents is two sessions.
        assert_ne!(name_key(Product::Claude, "a"), name_key(Product::Codex, "a"));
        assert_ne!(name_key(Product::Omp, "a"), name_key(Product::Pi, "a"));
    }

    #[test]
    fn an_agent_is_known_by_the_name_the_rail_and_the_shell_say() {
        let all = [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Cursor, Product::OpenCode];
        for product in all {
            assert_eq!(Product::named(product.key()), Some(product));
            assert_eq!(Product::named(product.name()), Some(product));
            assert_eq!(Product::named(&product.name().to_uppercase()), Some(product));
            // Each is told from the others in what is kept of the user's choices, and in the rail.
            assert_eq!(all.iter().filter(|other| other.key() == product.key() || other.name() == product.name()).count(), 1);
        }
        assert_eq!(Product::named(" Pi "), Some(Product::Pi));
        assert_eq!(Product::named("claude-code"), Some(Product::Claude));
        // Cursor Agent is `cursor-agent` to a shell and Cursor Agent to the rail; OpenCode is the same word in both.
        assert_eq!(Product::named("cursor-agent"), Some(Product::Cursor));
        assert_eq!(Product::named(" Cursor Agent "), Some(Product::Cursor));
        assert_eq!(Product::named("opencode"), Some(Product::OpenCode));
        assert_eq!(Product::named("OpenCode"), Some(Product::OpenCode));
        // Not the editor, not the chat's own program, not a word that merely has theirs in it.
        for other in ["", "pipeline", "pi-acp", "oh my pi", "omp2", "cursor", "Cursor", "cursor-agent-acp", "open code", "opencode-acp", "agent"] {
            assert_eq!(Product::named(other), None, "{other:?}");
        }
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-sessions-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// The agents' folders, each one in a folder of its own in `dir`.
    fn homes_in(dir: &Path) -> Homes {
        Homes { claude: dir.join("claude"), codex: dir.join("codex"), omp: dir.join("omp"), pi: dir.join("pi") }
    }

    fn write(path: &Path, lines: &[&str], age: u64, now: SystemTime) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut file = File::create(path).unwrap();
        for line in lines {
            writeln!(file, "{line}").unwrap();
        }
        file.set_modified(now - Duration::from_secs(age)).unwrap();
    }

    #[test]
    fn a_title_is_what_was_asked_in_a_line_and_not_what_a_program_added() {
        assert_eq!(title_of("  fix the   failing test\nand the other one"), Some("fix the failing test".to_string()));
        assert_eq!(title_of("\n\n  second line is the first\n"), Some("second line is the first".to_string()));
        for made in [
            "<command-name>/clear</command-name>",
            "<ide_opened_file>The user opened a.rs</ide_opened_file>",
            "Caveat: The messages below were generated by the user while running local commands.",
            "[Request interrupted by user]",
            "# AGENTS.md instructions for /w",
            "",
            "   \n  ",
        ] {
            assert_eq!(title_of(made), None, "{made}");
        }
        let long = "word ".repeat(60);
        let title = title_of(&long).unwrap();
        assert_eq!(title.chars().count(), TITLE);
        assert!(title.ends_with('\u{2026}') && !title.contains("  "), "{title}");
        // Letters that are more than one byte are not cut through.
        let wide = "\u{44f}".repeat(200);
        assert_eq!(title_of(&wide).unwrap().chars().count(), TITLE);
    }

    #[test]
    fn what_is_typed_to_go_back_is_the_agents_and_an_id_that_is_not_one_is_not_typed() {
        assert_eq!(Product::Claude.resume("0f5c-12ab"), Some("claude --resume 0f5c-12ab".to_string()));
        assert_eq!(Product::Codex.resume("01a116de-20ee-7c10"), Some("codex resume 01a116de-20ee-7c10".to_string()));
        assert_eq!(Product::Omp.resume("01a0fb89-997a-7000"), Some("omp --resume 01a0fb89-997a-7000".to_string()));
        assert_eq!(Product::Pi.resume("0192e3a1-7c4b-7000"), Some("pi --session 0192e3a1-7c4b-7000".to_string()));
        for bad in ["", "a b", "a;rm -rf ~", "$(x)", "a\nb", "`x`", "a'b", "a\"b"] {
            assert_eq!(Product::Claude.resume(bad), None, "{bad:?}");
            assert_eq!(Product::Codex.resume(bad), None, "{bad:?}");
            assert_eq!(Product::Omp.resume(bad), None, "{bad:?}");
            assert_eq!(Product::Pi.resume(bad), None, "{bad:?}");
            assert_eq!(Product::Pi.resume_as_chat(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn a_session_of_omp_is_gone_back_to_as_a_chat_by_loading_it_over_omps_own_acp() {
        // omp speaks its native RPC protocol (`omp --mode rpc`) and tells what was said in a session when it is loaded: the row of the card starts that,
        // named by the id, and the same words without an id begin a new conversation.
        assert_eq!(
            Product::Omp.resume_as_chat("01a0fb89-997a-7000"),
            Some("\"$CURSIO_BIN\" acp --name \"omp\" --resume 01a0fb89-997a-7000 -- omp --mode rpc".to_string())
        );
        assert_eq!(Product::Omp.chat(None), Some("\"$CURSIO_BIN\" acp --name \"omp\" -- omp --mode rpc".to_string()));
    }

    #[test]
    fn a_pane_that_goes_back_to_a_session_is_in_it_from_the_start_in_either_form() {
        for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
            // Its own screen: what `resume` types. As a chat: what `resume_as_chat` types. The session is the id either way.
            let (command, session) = product.resume_pane("0f5c-12ab", false, true).unwrap();
            assert_eq!((Some(command), session.as_str()), (product.resume("0f5c-12ab"), "0f5c-12ab"), "{product:?}");
            let (command, session) = product.resume_pane("0f5c-12ab", true, true).unwrap();
            assert_eq!((Some(command), session.as_str()), (product.resume_as_chat("0f5c-12ab"), "0f5c-12ab"), "{product:?}");
            // An id that is not typed is not the pane's either.
            for bad in ["", "a b", "--resume", "$(x)"] {
                assert_eq!(product.resume_pane(bad, false, true), None, "{product:?} {bad:?}");
                assert_eq!(product.resume_pane(bad, true, true), None, "{product:?} {bad:?}");
            }
        }
    }

    #[test]
    fn a_title_has_no_control_characters_or_marks_that_turn_text_round_whatever_the_agent_wrote() {
        let title = title_of("fix \u{1b}]0;evil\u{7} the \u{202e}build\u{200f}\tnow").unwrap();
        // An escape sequence is taken out whole, with what it carries (b3301): its tail (`]0;evil`) is no word of the title. The pin said the tail stayed.
        assert_eq!(title, "fix the build now");
        assert_eq!(title_of("\u{1b}\u{7}"), None);
        // What another computer says of a session is read the same way, and is no longer than a title is.
        let told = Told { product: Product::Claude, id: "a".into(), title: format!("x\u{1b}[31m{}", "y".repeat(5000)), cwd: "/p".into(), secs_ago: 5, archived: false, named: false };
        let title = told.past(SystemTime::now()).title;
        assert!(!title.contains('\u{1b}') && title.chars().count() <= TITLE, "{title:?}");
    }

    #[test]
    fn a_coloured_compiler_error_as_the_first_message_gives_its_words_and_none_of_its_colour() {
        // What `cargo` prints in colour (b3301): each colour is an escape sequence, and what stands in it (`1`, `38;5;9`, `0`) is no word of a title.
        let error = "\u{1b}[1m\u{1b}[38;5;9merror[E0425]\u{1b}[0m\u{1b}[1m: cannot find value `x` in this scope\u{1b}[0m\n \u{1b}[1m\u{1b}[38;5;12m--> \u{1b}[0msrc/main.rs:2:5";
        assert_eq!(title_of(error).as_deref(), Some("error[E0425]: cannot find value `x` in this scope"));
        // A name is read the same way.
        assert_eq!(name_of("\u{1b}[1m\u{1b}[38;5;9merror[E0425]\u{1b}[0m: cannot find value").as_deref(), Some("error[E0425]: cannot find value"));
        // A line that is only colour has no words, and the title is of the line after it.
        assert_eq!(title_of("\u{1b}[0m\nfix the build").as_deref(), Some("fix the build"));
    }

    #[cfg(unix)]
    #[test]
    fn a_pipe_that_is_named_like_a_session_file_is_none_and_is_not_waited_for() {
        let dir = std::env::temp_dir().join(format!("cursio-fifo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let fifo = dir.join("session.jsonl");
        let name = std::ffi::CString::new(fifo.to_str().unwrap()).unwrap();
        // SAFETY: a valid C string; a named pipe that nobody writes to is made.
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let seen = (head_lines(&fifo, HEAD).is_none(), read_small(&fifo).is_none(), digest_file(Product::Claude, &fifo).is_none());
            let _ = done.send(seen);
        });
        let seen = finished.recv_timeout(crate::testkit::slack_for(Duration::from_secs(5)));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(seen, Ok((true, true, true)), "a pipe was waited for");
        // A file is read as it was.
        let file = std::env::temp_dir().join(format!("cursio-regular-{}", std::process::id()));
        std::fs::write(&file, "a\nb\n").unwrap();
        assert_eq!(head_lines(&file, HEAD), Some(vec!["a\n".to_string(), "b\n".to_string()]));
        assert_eq!(read_small(&file).as_deref(), Some("a\nb\n"));
        let _ = std::fs::remove_file(&file);
    }

    #[test]
    fn an_id_that_would_be_an_option_of_the_agent_is_not_typed() {
        for bad in ["--dangerously-bypass-approvals-and-sandbox", "--dangerously-skip-permissions", "-p", "-", "--"] {
            for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Cursor, Product::OpenCode] {
                assert_eq!(product.resume(bad), None, "{product:?} {bad:?}");
                assert_eq!(product.terminal(Some(bad)), None, "{product:?} {bad:?}");
                assert_eq!(product.chat(Some(bad)), None, "{product:?} {bad:?}");
            }
        }
        // A dash inside is part of an id (they are mostly made of them).
        assert_eq!(Product::Codex.resume("a-b-c").as_deref(), Some("codex resume a-b-c"));
    }

    #[test]
    fn cursor_agent_and_opencode_are_gone_back_to_in_their_own_screen_or_as_a_chat_and_keep_no_file_that_is_read() {
        let (cursor_id, opencode_id) = ("5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44", "ses_5f0b3e3b8ffeB6ZfF1d4ulWqHk");
        // Their own screen: the program alone, or the program told which session (OpenCode's flag is `--session`, which is
        // in its help; Cursor Agent's is `--resume`).
        assert_eq!(Product::Cursor.terminal(None).as_deref(), Some("cursor-agent"));
        assert_eq!(Product::Cursor.resume(cursor_id).as_deref(), Some("cursor-agent --resume 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44"));
        assert_eq!(Product::Cursor.terminal(Some(cursor_id)), Product::Cursor.resume(cursor_id));
        assert_eq!(Product::OpenCode.terminal(None).as_deref(), Some("opencode"));
        assert_eq!(Product::OpenCode.resume(opencode_id).as_deref(), Some("opencode --session ses_5f0b3e3b8ffeB6ZfF1d4ulWqHk"));
        assert_eq!(Product::OpenCode.terminal(Some(opencode_id)), Product::OpenCode.resume(opencode_id));
        // As a chat: `cursio acp` runs the agent's own ACP server (what the list of known agents says), told the session.
        assert_eq!(Product::Cursor.chat(None).as_deref(), Some(r#""$CURSIO_BIN" acp --name "Cursor Agent" -- cursor-agent acp"#));
        assert_eq!(
            Product::Cursor.resume_as_chat(cursor_id).as_deref(),
            Some(r#""$CURSIO_BIN" acp --name "Cursor Agent" --resume 5c1b2f7e-30d4-4a8e-9b61-0f2e7d3a9c44 -- cursor-agent acp"#)
        );
        assert_eq!(Product::OpenCode.chat(None).as_deref(), Some(r#""$CURSIO_BIN" acp --name "OpenCode" -- opencode acp"#));
        assert_eq!(
            Product::OpenCode.resume_as_chat(opencode_id).as_deref(),
            Some(r#""$CURSIO_BIN" acp --name "OpenCode" --resume ses_5f0b3e3b8ffeB6ZfF1d4ulWqHk -- opencode acp"#)
        );
        // Neither lists a file, and what is read of a file is not read for them (they have none): not even a file that is there.
        let file = std::env::temp_dir().join(format!("cursio-no-fold-{}", std::process::id()));
        std::fs::write(&file, "{\"type\":\"user\",\"message\":{\"content\":\"hi\"}}\n").unwrap();
        for product in [Product::Cursor, Product::OpenCode] {
            assert!(!product.keeps_files(), "{product:?}");
            assert!(Fold::of(product).is_none(), "{product:?}");
            assert_eq!(digest_file(product, &file), None, "{product:?}");
            let mut kinds = Kinds::default();
            kinds.add(product, Usage { fresh: 5, out: 5, cached: 5, ..Default::default() });
            assert_eq!(kinds.total(), 10, "{product:?} adds its Thread usage to Kinds");
        }
        let _ = std::fs::remove_file(&file);
        for product in [Product::Claude, Product::Codex, Product::Omp, Product::Pi] {
            assert!(product.keeps_files(), "{product:?}");
        }
        // Their sessions are named like the others', under the agent.
        assert_eq!(name_key(Product::Cursor, cursor_id), format!("cursor-agent:{cursor_id}"));
        assert_ne!(name_key(Product::OpenCode, "a"), name_key(Product::Cursor, "a"));
        // An id that a shell would do more with, or that the agent would take for an option, is not typed in either form.
        for bad in ["", "a b", "a;rm -rf ~", "$(x)", "a\nb", "-s", "--resume", "a.b", "a:b"] {
            for product in [Product::Cursor, Product::OpenCode] {
                assert_eq!(product.terminal(Some(bad)), None, "{product:?} {bad:?}");
                assert_eq!(product.resume_as_chat(bad), None, "{product:?} {bad:?}");
            }
        }
    }

    #[test]
    fn pi_is_gone_back_to_in_a_pane_that_starts_pi_by_its_flag_or_as_a_chat_by_its_adapter() {
        // As it is in its own screen: pi alone, or pi told which session.
        assert_eq!(Product::Pi.terminal(None).as_deref(), Some("pi"));
        assert_eq!(Product::Pi.terminal(Some("p-1_a")).as_deref(), Some("pi --session p-1_a"));
        // As a chat: Cursio runs the adapter of the ACP registry, which is told the session to go back to.
        // fix153 t1: the card pins the version of the adapter (`PACKAGE@VERSION`), so the line it starts with names it.
        assert_eq!(Product::Pi.chat(None).as_deref(), Some(r#""$CURSIO_BIN" acp --name "pi" -- npx -y pi-acp@0.0.35"#));
        assert_eq!(
            Product::Pi.resume_as_chat("p-1_a").as_deref(),
            Some(r#""$CURSIO_BIN" acp --name "pi" --resume p-1_a -- npx -y pi-acp@0.0.35"#)
        );
        // An id that is not one is not typed in either.
        assert_eq!(Product::Pi.terminal(Some("p 1")), None);
        assert_eq!(Product::Pi.chat(Some("p;1")), None);
    }

    #[test]
    fn claude_names_the_folder_of_a_project_by_its_path() {
        assert_eq!(claude_folder(Path::new("/Users/me/Projects/app")), "-Users-me-Projects-app");
        assert_eq!(claude_folder(Path::new("/Users/me/.bb/dev_1/a b")), "-Users-me--bb-dev-1-a-b");
    }

    #[test]
    fn a_letter_beyond_the_first_plane_is_two_dashes_in_the_folder_of_a_project_as_claude_code_counts_it() {
        // Claude Code is a JavaScript program: it makes a dash of each unit of UTF-16 that is no letter or digit of ASCII (`replace(/[^a-zA-Z0-9]/g, "-")`), and a character after U+FFFF is two units.
        assert_eq!(claude_folder(Path::new("/Users/me/\u{1f680}app")), "-Users-me---app", "an emoji");
        assert_eq!(claude_folder(Path::new("/Users/me/\u{20bb7}\u{e9}")), "-Users-me----", "a letter of the second plane, then one of the first that is no ASCII");
    }

    #[test]
    fn the_homes_are_where_the_environment_says_and_else_in_the_home_folder() {
        // The paths are whole ones of the system that runs the test (`testkit::whole`): a path with no drive is no whole path on Windows.
        use crate::testkit::whole;
        let home_text = whole("/Users/me");
        let home = Path::new(&home_text);
        assert_eq!(
            Homes::of(home, None, None, None, None),
            Homes {
                claude: whole("/Users/me/.claude").into(),
                codex: whole("/Users/me/.codex").into(),
                omp: whole("/Users/me/.omp/agent").into(),
                pi: whole("/Users/me/.pi/agent").into(),
            }
        );
        assert_eq!(
            Homes::of(home, Some(whole("/x/claude").into()), Some(whole("/y/codex").into()), Some(whole("/z/omp").into()), Some(whole("/v/pi").into())),
            Homes { claude: whole("/x/claude").into(), codex: whole("/y/codex").into(), omp: whole("/z/omp").into(), pi: whole("/v/pi").into() }
        );
        // A folder that is not a whole path is not one the agents would use either.
        let relative = Homes::of(home, Some("rel".into()), None, Some("rel".into()), Some("rel".into()));
        assert_eq!(
            (relative.claude, relative.omp, relative.pi),
            (whole("/Users/me/.claude").into(), whole("/Users/me/.omp/agent").into(), whole("/Users/me/.pi/agent").into())
        );
    }

    #[test]
    fn the_sessions_of_claude_that_are_over_are_listed_newest_first_with_what_was_asked() {
        let dir = folder("claude");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = homes_in(&dir);
        let mine = homes.claude.join("projects").join(claude_folder(root));
        let user = |text: &str, extra: &str| {
            format!(r#"{{"type":"user","cwd":"/w/app","sessionId":"x"{extra},"message":{{"role":"user","content":{text}}}}}"#)
        };
        // Written first, asked first.
        write(
            &mine.join("aaaa-1111.jsonl"),
            &[
                r#"{"type":"queue-operation","operation":"enqueue","sessionId":"aaaa-1111"}"#,
                &user(r#""fix the failing test""#, ""),
                &user(r#""and then the other""#, ""),
            ],
            3 * 86_400,
            now,
        );
        // Begins with a command, and what was asked is in a list of parts, after one that is no words.
        write(
            &mine.join("bbbb-2222.jsonl"),
            &[
                &user(r#""<command-name>/clear</command-name>""#, ""),
                &user(r#"[{"type":"tool_result","content":"x"}]"#, ""),
                &user(r#"[{"type":"text","text":"<ide_opened_file>a</ide_opened_file>"},{"type":"text","text":"size of the rail"}]"#, ""),
            ],
            3600,
            now,
        );
        // Only what a helper was asked, and a note that is meant for the agent: nothing the user asked.
        write(&mine.join("cccc-3333.jsonl"), &[&user(r#""helper work""#, r#","isSidechain":true"#)], 100, now);
        write(&mine.join("dddd-4444.jsonl"), &[&user(r#""a reminder""#, r#","isMeta":true"#)], 100, now);
        // Not even lines.
        write(&mine.join("eeee-5555.jsonl"), &["not json", "{"], 100, now);
        // A folder inside the project is the project's; one that only begins with its name is not.
        let inside = homes.claude.join("projects").join(claude_folder(&root.join("sub")));
        write(
            &inside.join("ffff-6666.jsonl"),
            &[r#"{"type":"user","cwd":"/w/app/sub","message":{"content":"in a folder of it"}}"#],
            7200,
            now,
        );
        let other = homes.claude.join("projects").join(format!("{}-two", claude_folder(root)));
        write(&other.join("gggg-7777.jsonl"), &[r#"{"type":"user","cwd":"/w/app-two","message":{"content":"another"}}"#], 10, now);
        // One that is going on: the program that has it is there.
        write(&mine.join("hhhh-8888.jsonl"), &[&user(r#""being worked in""#, "")], 10, now);
        let registry = homes.claude.join("sessions");
        write(
            &registry.join(format!("{}.json", std::process::id())),
            &[&format!(r#"{{"pid":{},"sessionId":"hhhh-8888","cwd":"/w/app"}}"#, std::process::id())],
            10,
            now,
        );
        // One that was, and its program is gone: it is over.
        write(&mine.join("iiii-9999.jsonl"), &[&user(r#""was worked in""#, "")], 5000, now);
        write(&registry.join("999999.json"), &[r#"{"pid":999999,"sessionId":"iiii-9999","cwd":"/w/app"}"#], 5000, now);

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str, &str)> =
            found.iter().map(|past| (past.id.as_str(), past.title.as_str(), past.cwd.to_str().unwrap())).collect();
        assert_eq!(
            told,
            [
                ("bbbb-2222", "size of the rail", "/w/app"),
                ("iiii-9999", "was worked in", "/w/app"),
                ("ffff-6666", "in a folder of it", "/w/app/sub"),
                ("aaaa-1111", "fix the failing test", "/w/app"),
            ]
        );
        assert!(found.iter().all(|past| past.product == Product::Claude));
        // As many as were asked for.
        assert_eq!(earlier(root, &homes, 2, now).len(), 2);
        // Nowhere to look, nothing to list.
        assert!(earlier(Path::new("/w/none"), &homes, 20, now).is_empty());
        let nowhere = Homes { claude: dir.join("x"), codex: dir.join("y"), omp: dir.join("z"), pi: dir.join("w") };
        assert!(earlier(root, &nowhere, 20, now).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn a_project_that_is_reached_through_a_link_has_the_sessions_that_were_told_by_its_real_path() {
        let dir = folder("link");
        let now = SystemTime::now();
        let real = dir.join("real").join("app");
        std::fs::create_dir_all(&real).unwrap();
        crate::os_fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let homes = homes_in(&dir);
        // What the agents were told by the system is the path that has no link in it.
        let real = crate::os_fs::canonical(&real).unwrap();
        let line = format!(r#"{{"type":"user","cwd":"{}","message":{{"content":"through a link"}}}}"#, real.display());
        write(&homes.claude.join("projects").join(claude_folder(&real)).join("aaaa-1111.jsonl"), &[&line], 100, now);
        let asked = dir.join("link").join("app");
        let found = earlier(&asked, &homes, 10, now);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].title.as_str(), found[0].cwd.as_path()), ("through a link", real.as_path()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_sessions_of_codex_are_the_ones_of_the_project_that_are_not_being_written_to() {
        // The folders are whole paths of the system that runs the test, and are written into the JSON as it writes a path.
        use crate::testkit::{in_json, whole};
        let dir = folder("codex");
        let now = SystemTime::now();
        let (app, app_crate, other) = (whole("/w/app"), whole("/w/app/crate"), whole("/w/other"));
        let root = Path::new(&app);
        let homes = homes_in(&dir);
        let days = homes.codex.join("sessions");
        let meta = |id: &str, cwd: &str| {
            format!(r#"{{"type":"session_meta","payload":{{"id":"{id}","cwd":"{}","base_instructions":"{}"}}}}"#, in_json(Path::new(cwd)), "x".repeat(40_000))
        };
        let said = |text: &str| format!(r#"{{"type":"event_msg","payload":{{"type":"user_message","message":"{text}"}}}}"#);
        write(
            &days.join("2026/09/20/rollout-2026-09-20T10-00-00-aaaa.jsonl"),
            &[&meta("aaaa", &app), r#"{"type":"turn_context","payload":{}}"#, &said("add the settings page")],
            5 * 86_400,
            now,
        );
        // What it was asked is only in the conversation, after the text of the instructions it was given.
        write(
            &days.join("2026/09/24/rollout-2026-09-24T10-00-00-bbbb.jsonl"),
            &[
                &meta("bbbb", &app_crate),
                r##"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"# AGENTS.md instructions for /w/app"}]}}"##,
                r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"<environment_context>x</environment_context>"}]}}"#,
                r#"{"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"hello"}]}}"#,
                r#"{"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"why is the build slow"}]}}"#,
            ],
            3600,
            now,
        );
        // Another project's, one that asked nothing yet, and one that is being written to.
        write(&days.join("2026/09/24/rollout-2026-09-24T11-00-00-cccc.jsonl"), &[&meta("cccc", &other), &said("elsewhere")], 3000, now);
        write(&days.join("2026/09/24/rollout-2026-09-24T12-00-00-dddd.jsonl"), &[&meta("dddd", &app)], 2000, now);
        write(&days.join("2026/09/25/rollout-2026-09-25T09-00-00-eeee.jsonl"), &[&meta("eeee", &app), &said("going on")], 5, now);
        // A file that is not a session, and one that begins with something else.
        write(&days.join("2026/09/25/notes.jsonl"), &[&meta("ffff", &app), &said("not a rollout")], 100, now);
        write(&days.join("2026/09/25/rollout-2026-09-25T10-00-00-gggg.jsonl"), &[r#"{"type":"other"}"#, &said("no meta")], 100, now);

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str)> = found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect();
        assert_eq!(told, [("bbbb", "why is the build slow"), ("aaaa", "add the settings page")]);
        assert_eq!(found[0].cwd, Path::new(&app_crate));
        assert!(found.iter().all(|past| past.product == Product::Codex));
        let _ = std::fs::remove_dir_all(&dir);
    }

    // These are the names that omp 15 and older made, that pi makes, and that every omp makes for a place outside the home folder. They are no longer the
    // only names of an omp folder of sessions: omp 18.20 names a place under home by the path below it (`-Projects`), which `omp_sessions` reads as well
    // (`omp_home_names_tests`).
    #[test]
    fn omp_names_the_folder_of_a_place_by_its_path() {
        assert_eq!(omp_folder(Path::new("/private/tmp")), "--private-tmp--");
        assert_eq!(omp_folder(Path::new("/private/tmp/cursio-ompgui.1Di3bT/work")), "--private-tmp-cursio-ompgui.1Di3bT-work--");
        assert_eq!(omp_folder(Path::new("/Users/me/.bb/dev_1")), "--Users-me-.bb-dev_1--");
    }

    #[test]
    fn the_sessions_of_omp_are_the_ones_of_the_project_that_are_not_being_written_to() {
        let dir = folder("omp");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = homes_in(&dir);
        let mine = homes.omp.join("sessions").join(omp_folder(root));
        let head = |title: &str| format!(r#"{{"type":"title","v":1,"title":"{title}","source":"auto","updatedAt":"2026-09-20T10:00:00Z","pad":"          "}}"#);
        let session = |id: &str, cwd: &str| format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00Z","cwd":"{cwd}"}}"#);
        let asked = |text: &str| {
            format!(r#"{{"type":"message","id":"m1","parentId":null,"message":{{"role":"user","content":[{{"type":"text","text":"{text}"}}]}}}}"#)
        };
        // The title omp wrote for it.
        write(
            &mine.join("2026-09-20T10-00-00-000Z_aaaa-1111.jsonl"),
            &[&head("Speed up the parser"), &session("aaaa-1111", "/w/app"), &asked("a long first question")],
            4 * 86_400,
            now,
        );
        // No title yet (it is written after the first answer): what was asked first.
        write(
            &mine.join("2026-09-24T10-00-00-000Z_bbbb-2222.jsonl"),
            &[&head(""), &session("bbbb-2222", "/w/app"), r#"{"type":"model_change","id":"m0"}"#, &asked("why is the build slow")],
            3600,
            now,
        );
        // A session of a folder in the project is the project's.
        write(
            &homes.omp.join("sessions").join(omp_folder(&root.join("crate"))).join("2026-09-25T10-00-00-000Z_cccc-3333.jsonl"),
            &[&head("In a folder of it"), &session("cccc-3333", "/w/app/crate")],
            7200,
            now,
        );
        // One that is being written to, one of a place that only begins with the name, one that asked nothing and
        // has no title, and one with an id that is not one.
        write(&mine.join("2026-09-26T10-00-00-000Z_dddd-4444.jsonl"), &[&head("Going on"), &session("dddd-4444", "/w/app")], 5, now);
        write(
            &homes.omp.join("sessions").join(omp_folder(Path::new("/w/app-two"))).join("2026-09-26T10-00-00-000Z_eeee-5555.jsonl"),
            &[&head("Another project"), &session("eeee-5555", "/w/app-two")],
            100,
            now,
        );
        write(&mine.join("2026-09-27T10-00-00-000Z_ffff-6666.jsonl"), &[&head(""), &session("ffff-6666", "/w/app")], 100, now);
        write(&mine.join("2026-09-27T11-00-00-000Z_gggg-7777.jsonl"), &[&head("Odd"), &session("gg gg;rm", "/w/app")], 100, now);
        // The folder omp keeps next to a session for what the session made is not a session.
        std::fs::create_dir_all(mine.join("2026-09-20T10-00-00-000Z_aaaa-1111")).unwrap();
        // Not even lines.
        write(&mine.join("2026-09-27T12-00-00-000Z_hhhh-8888.jsonl"), &["not json", "{"], 100, now);

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str, &str)> =
            found.iter().map(|past| (past.id.as_str(), past.title.as_str(), past.cwd.to_str().unwrap())).collect();
        // The one with an id that is not one is listed (it is not typed: `resume` says so), the others are not.
        assert_eq!(
            told,
            [
                ("gg gg;rm", "Odd", "/w/app"),
                ("bbbb-2222", "why is the build slow", "/w/app"),
                ("cccc-3333", "In a folder of it", "/w/app/crate"),
                ("aaaa-1111", "Speed up the parser", "/w/app"),
            ]
        );
        assert!(found.iter().all(|past| past.product == Product::Omp));
        assert_eq!(Product::Omp.resume("gg gg;rm"), None);
        // Nowhere to look, nothing to list.
        assert!(earlier(Path::new("/w/none"), &homes, 20, now).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn omp_says_where_it_was_as_it_saw_it_and_names_the_folder_by_the_real_path() {
        let dir = folder("omplink");
        let now = SystemTime::now();
        let real = dir.join("real").join("app");
        std::fs::create_dir_all(&real).unwrap();
        crate::os_fs::symlink(dir.join("real"), dir.join("link")).unwrap();
        let real = crate::os_fs::canonical(&real).unwrap();
        let homes = homes_in(&dir);
        // The folder is named by the real path, and the session says the one with the link in it.
        let through = dir.join("link").join("app");
        let session = format!(r#"{{"type":"session","version":3,"id":"aaaa","timestamp":"x","cwd":"{}"}}"#, through.display());
        write(
            &homes.omp.join("sessions").join(omp_folder(&real)).join("2026-09-20T10-00-00-000Z_aaaa.jsonl"),
            &[r#"{"type":"title","v":1,"title":"through a link","source":"auto","updatedAt":"x","pad":""}"#, &session],
            100,
            now,
        );
        let found = earlier(&real, &homes, 10, now);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!((found[0].title.as_str(), found[0].product), ("through a link", Product::Omp));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A header of a session of pi, as pi is taken to write it: the first line of the file.
    fn pi_header(id: &str, cwd: &str) -> String {
        format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-09-20T10:00:00.000Z","cwd":"{cwd}"}}"#)
    }

    /// A line of what the user asked, as pi is taken to write it: a record of a message of the user.
    fn pi_asked(text: &str) -> String {
        format!(
            r#"{{"type":"message","id":"m1","parentId":null,"timestamp":"2026-09-20T10:00:01.000Z","message":{{"role":"user","content":[{{"type":"text","text":"{text}"}}],"timestamp":1}}}}"#
        )
    }

    #[test]
    fn the_sessions_of_pi_are_the_ones_of_the_project_that_are_not_being_written_to() {
        let dir = folder("pi");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = homes_in(&dir);
        let mine = homes.pi.join("sessions").join(omp_folder(root));
        let file = |id: &str| format!("2026-09-2x_{id}.jsonl");
        let reply = r#"{"type":"message","id":"m2","parentId":"m1","message":{"role":"assistant","content":[{"type":"text","text":"On it."}]}}"#;
        // pi has no title line: the session begins with its header, and is told by what was asked first, though
        // what the agent chose and said comes before it.
        write(
            &mine.join(file("aaaa-1111")),
            &[
                &pi_header("aaaa-1111", "/w/app"),
                r#"{"type":"model_change","id":"m0","parentId":null,"provider":"p","modelId":"m"}"#,
                r#"{"type":"thinking_level_change","id":"m00","parentId":"m0","thinkingLevel":"off"}"#,
                &pi_asked("make the loader faster"),
                reply,
                &pi_asked("and then the other"),
            ],
            4 * 86_400,
            now,
        );
        // A line in it that is not a record is skipped, and what was asked may be words and not a list of parts.
        write(
            &mine.join(file("bbbb-2222")),
            &[
                &pi_header("bbbb-2222", "/w/app"),
                "this is not json",
                "{",
                r#"{"type":"message","id":"m1","message":{"role":"user","content":"why is the build slow"}}"#,
            ],
            3600,
            now,
        );
        // A name that a later pi gives (the last of them is the name), and what it was asked first is not the title.
        write(
            &mine.join(file("cccc-3333")),
            &[
                &pi_header("cccc-3333", "/w/app"),
                &pi_asked("first question"),
                r#"{"type":"session_info","id":"m3","parentId":"m1","timestamp":"2026-09-20T10:05:00.000Z","name":"Fix the loader"}"#,
                reply,
                r#"{"type":"session_info","id":"m4","parentId":"m2","timestamp":"2026-09-20T10:06:00.000Z","name":"  Speed up the loader  "}"#,
            ],
            7200,
            now,
        );
        // A session of a folder in the project is the project's.
        write(
            &homes.pi.join("sessions").join(omp_folder(&root.join("crate"))).join(file("dddd-4444")),
            &[&pi_header("dddd-4444", "/w/app/crate"), &pi_asked("In a folder of it")],
            9000,
            now,
        );
        // The header is the line that says `session`, wherever it is.
        write(
            &mine.join(file("eeee-5555")),
            &[r#"{"type":"custom","customType":"x","data":{}}"#, &pi_header("eeee-5555", "/w/app"), &pi_asked("after other records")],
            20_000,
            now,
        );
        // A name that was taken away again is no name: what was asked first.
        write(
            &mine.join(file("ffff-6666")),
            &[
                &pi_header("ffff-6666", "/w/app"),
                &pi_asked("keep the question"),
                r#"{"type":"session_info","id":"m3","name":"A name"}"#,
                r#"{"type":"session_info","id":"m4","name":""}"#,
            ],
            30_000,
            now,
        );
        // One that is being written to, one that the header puts in another project (the name of the folder is the
        // same, as it is for a path with dashes: see the next test), one that asked nothing and has no name,
        // one that has no header, and one that is no file of a session.
        write(&mine.join(file("gggg-7777")), &[&pi_header("gggg-7777", "/w/app"), &pi_asked("going on")], 5, now);
        write(&mine.join(file("hhhh-8888")), &[&pi_header("hhhh-8888", "/w/app-two"), &pi_asked("another project")], 100, now);
        write(&mine.join(file("iiii-9999")), &[&pi_header("iiii-9999", "/w/app"), reply], 100, now);
        write(&mine.join(file("jjjj-0000")), &[&pi_asked("no header")], 100, now);
        write(&mine.join("notes.txt"), &[&pi_header("kkkk", "/w/app"), &pi_asked("not a session")], 100, now);
        // The folder pi keeps next to a session is not one.
        std::fs::create_dir_all(mine.join(file("aaaa-1111").replace(".jsonl", ""))).unwrap();

        let found = earlier(root, &homes, 20, now);
        let told: Vec<(&str, &str, &str)> =
            found.iter().map(|past| (past.id.as_str(), past.title.as_str(), past.cwd.to_str().unwrap())).collect();
        assert_eq!(
            told,
            [
                ("bbbb-2222", "why is the build slow", "/w/app"),
                ("cccc-3333", "Speed up the loader", "/w/app"),
                ("dddd-4444", "In a folder of it", "/w/app/crate"),
                ("eeee-5555", "after other records", "/w/app"),
                ("ffff-6666", "keep the question", "/w/app"),
                ("aaaa-1111", "make the loader faster", "/w/app"),
            ]
        );
        assert!(found.iter().all(|past| past.product == Product::Pi));
        assert_eq!(found[0].file.as_deref(), Some(mine.join(file("bbbb-2222")).as_path()));
        // It is gone back to by pi's flag, in the folder it was in.
        assert_eq!(found[1].product.resume(&found[1].id).as_deref(), Some("pi --session cccc-3333"));
        // As many as were asked for; nowhere to look, nothing to list.
        assert_eq!(earlier(root, &homes, 2, now).len(), 2);
        assert!(earlier(Path::new("/w/none"), &homes, 20, now).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn real_pi_0_73_1_session_fixture_is_listed_and_session_info_name_wins() {
        let dir = folder("pi_real_0_73_1");
        let now = SystemTime::now();
        let homes = homes_in(&dir);
        let root = Path::new("/private/tmp/pi-probe-work");
        let roots = vec![root.to_path_buf()];
        let session_dir = homes.pi.join("sessions").join(omp_folder(root));
        assert_eq!(omp_folder(root), "--private-tmp-pi-probe-work--");
        std::fs::create_dir_all(&session_dir).unwrap();

        let real_fixture = include_str!("sessions/pi_0.73.1_real_session.jsonl");
        let file_name = "2026-10-18T17-06-02-445Z_01a14ffa-3e4a-75ce-9d6b-8ee87c471914.jsonl";
        let path = session_dir.join(file_name);
        std::fs::write(&path, real_fixture).unwrap();
        let file_time = now - Duration::from_secs(120);
        crate::os_fs::set_modified(&path, file_time).unwrap();

        let found = omp_sessions(Product::Pi, &roots, &homes.pi, now, false, Reach::ALL);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].product, Product::Pi);
        assert_eq!(found[0].id, "01a14ffa-3e4a-75ce-9d6b-8ee87c471914");
        assert_eq!(found[0].cwd, root);
        assert_eq!(found[0].at, file_time);
        assert_eq!(found[0].title, "say hello in two sentences");
        assert_eq!(
            Product::Pi.resume(&found[0].id).as_deref(),
            Some("pi --session 01a14ffa-3e4a-75ce-9d6b-8ee87c471914")
        );

        // Folding the real Pi 0.73.1 session sums both assistant messages' usage and extracts the recap.
        let digest = digest_file(Product::Pi, &path).expect("digest of real pi fixture");
        assert_eq!(digest.usage, Some(Usage { fresh: 24, out: 18, cached: 0, ..Default::default() }));
        assert_eq!(
            digest.models,
            vec![ByModel { model: Some("fake".to_string()), usage: Usage { fresh: 24, out: 18, cached: 0, ..Default::default() } }]
        );
        assert_eq!(digest.recap.as_deref(), Some("Hello from the stand-in model."));

        // Appending a `session_info` record with a `name` overrides the first user message as the session title.
        let named_fixture = format!(
            "{real_fixture}{{\"type\":\"session_info\",\"id\":\"99aabbcc\",\"parentId\":\"7ccbb5a2\",\"timestamp\":\"2026-10-18T17:07:00.000Z\",\"name\":\"Named Pi Session\"}}\n"
        );
        std::fs::write(&path, named_fixture).unwrap();
        crate::os_fs::set_modified(&path, file_time).unwrap();

        let found_named = omp_sessions(Product::Pi, &roots, &homes.pi, now, false, Reach::ALL);
        assert_eq!(found_named.len(), 1);
        assert_eq!(found_named[0].id, "01a14ffa-3e4a-75ce-9d6b-8ee87c471914");
        assert_eq!(found_named[0].title, "Named Pi Session");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_name_with_dashes_in_it_is_the_folder_of_more_than_one_place_and_the_header_says_which() {
        let dir = folder("pidash");
        let now = SystemTime::now();
        let homes = homes_in(&dir);
        // A dash in a name and a slash are the same to the folder pi is taken to keep a place's sessions in,
        // and the folder of a place that begins with another's name begins with the other's.
        assert_eq!(omp_folder(Path::new("/w/my-app")), "--w-my-app--");
        assert_eq!(omp_folder(Path::new("/w/my/app")), "--w-my-app--");
        assert_eq!(omp_folder(Path::new("/w/my-app-two")), "--w-my-app-two--");
        let sessions = homes.pi.join("sessions");
        write(
            &sessions.join("--w-my-app--").join("1_dash.jsonl"),
            &[&pi_header("dash", "/w/my-app"), &pi_asked("in the one with a dash")],
            100,
            now,
        );
        write(
            &sessions.join("--w-my-app--").join("1_slash.jsonl"),
            &[&pi_header("slash", "/w/my/app"), &pi_asked("in the one with a slash")],
            200,
            now,
        );
        write(
            &sessions.join("--w-my-app-two--").join("1_two.jsonl"),
            &[&pi_header("two", "/w/my-app-two"), &pi_asked("in the one that begins with its name")],
            300,
            now,
        );
        let ids = |root: &str| -> Vec<String> {
            earlier(Path::new(root), &homes, 20, now).into_iter().map(|past| past.id).collect()
        };
        // The folder says where to look, and what the header says is where the session was.
        assert_eq!(ids("/w/my-app"), ["dash"]);
        assert_eq!(ids("/w/my/app"), ["slash"]);
        assert_eq!(ids("/w/my-app-two"), ["two"]);
        assert_eq!(ids("/w/my"), ["slash"]);
        assert_eq!(ids("/w"), ["dash", "slash", "two"]);
        assert!(ids("/w/my-ap").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn where_omp_and_pi_are_told_one_folder_the_sessions_in_it_are_listed_once_as_omps() {
        let dir = folder("pione");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = Homes { pi: dir.join("omp"), ..homes_in(&dir) };
        write(
            &homes.omp.join("sessions").join(omp_folder(root)).join("1_s1.jsonl"),
            &[&pi_header("s1", "/w/app"), &pi_asked("in the one folder")],
            100,
            now,
        );
        let found = earlier(root, &homes, 20, now);
        assert_eq!(found.iter().map(|past| (past.id.as_str(), past.product)).collect::<Vec<_>>(), [("s1", Product::Omp)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_name_that_a_session_info_record_gives_is_looked_for_in_the_files_of_pi_and_not_in_omps() {
        let dir = folder("pinamed");
        let now = SystemTime::now();
        let root = Path::new("/w/app");
        let homes = homes_in(&dir);
        let lines = |id: &str| {
            [
                r#"{"type":"title","title":"What omp called it","source":"auto"}"#.to_string(),
                pi_header(id, "/w/app"),
                pi_asked("what was asked"),
                r#"{"type":"session_info","name":"A name that is pi's"}"#.to_string(),
            ]
        };
        for (home, id) in [(&homes.omp, "o1"), (&homes.pi, "p1")] {
            let lines = lines(id);
            let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
            write(&home.join("sessions").join(omp_folder(root)).join(format!("1_{id}.jsonl")), &lines, 100, now);
        }
        let found = earlier(root, &homes, 20, now);
        let titles: Vec<(&str, &str)> = found.iter().map(|past| (past.id.as_str(), past.title.as_str())).collect();
        assert!(titles.contains(&("o1", "What omp called it")), "{titles:?}");
        assert!(titles.contains(&("p1", "A name that is pi's")), "{titles:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_computer_tells_of_what_its_sessions_used_has_those_of_pi_as_pis() {
        let dir = folder("pitold");
        let now = SystemTime::now();
        let root = PathBuf::from("/w/app");
        let homes = homes_in(&dir);
        write(
            &homes.pi.join("sessions").join(omp_folder(&root)).join("1_p1.jsonl"),
            &[
                &pi_header("p1", "/w/app"),
                &pi_asked("do it"),
                r#"{"type":"message","id":"a","message":{"role":"assistant","content":[{"type":"text","text":"Done it."}],"usage":{"input":100,"output":10,"cacheRead":500,"cacheWrite":20}}}"#,
            ],
            3600,
            now,
        );
        let told = used_in(&homes, std::slice::from_ref(&root), 5, None, now);
        assert_eq!(told.len(), 1, "{told:?}");
        assert_eq!((told[0].product, told[0].id.as_str(), told[0].root.as_str()), (Product::Pi, "p1", "/w/app"));
        // The 20 tokens that pi says it wrote to the cache are in the fresh ones, and are a write of five minutes (b1446).
        assert_eq!(told[0].usage, Some(Usage { fresh: 120, out: 10, cached: 500, wrote_5m: 20, ..Default::default() }));
        // It is heard as pi's, whichever computer it came from.
        let used = told[0].used(now).unwrap();
        assert_eq!((used.product, used.usage.total()), (Product::Pi, 130));
        assert!(serde_json::to_string(&told[0]).unwrap().contains(r#""product":"pi""#));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn all_the_agents_are_listed_together_by_when_they_were_last_at_work() {
        // The folder is a whole path of the system that runs the test, and is written into the JSON as it writes a path.
        use crate::testkit::{in_json, whole};
        let dir = folder("both");
        let now = SystemTime::now();
        let app = whole("/w/app");
        let (root, cwd) = (Path::new(&app), in_json(Path::new(&app)));
        let homes = homes_in(&dir);
        write(
            &homes.claude.join("projects").join(claude_folder(root)).join("c1.jsonl"),
            &[&format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"content":"from claude"}}}}"#)],
            9000,
            now,
        );
        write(
            &homes.codex.join("sessions/2026/09/25/rollout-2026-09-25T09-00-00-x1.jsonl"),
            &[
                &format!(r#"{{"type":"session_meta","payload":{{"id":"x1","cwd":"{cwd}"}}}}"#),
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"from codex"}}"#,
            ],
            100_000,
            now,
        );
        write(
            &homes.codex.join("sessions/2026/09/26/rollout-2026-09-26T09-00-00-x2.jsonl"),
            &[
                &format!(r#"{{"type":"session_meta","payload":{{"id":"x2","cwd":"{cwd}"}}}}"#),
                r#"{"type":"event_msg","payload":{"type":"user_message","message":"newer, from codex"}}"#,
            ],
            100,
            now,
        );
        write(
            &homes.omp.join("sessions").join(omp_folder(root)).join("2026-09-26T10-00-00-000Z_o1.jsonl"),
            &[
                r#"{"type":"title","v":1,"title":"from omp","source":"auto","updatedAt":"x","pad":""}"#,
                &format!(r#"{{"type":"session","version":3,"id":"o1","timestamp":"x","cwd":"{cwd}"}}"#),
            ],
            5000,
            now,
        );
        write(
            &homes.pi.join("sessions").join(omp_folder(root)).join("2026-09-26T11-00-00-000Z_p1.jsonl"),
            &[&pi_header("p1", &cwd), &pi_asked("from pi")],
            7000,
            now,
        );
        let found = earlier(root, &homes, 20, now);
        let order: Vec<(Product, &str)> = found.iter().map(|past| (past.product, past.id.as_str())).collect();
        assert_eq!(
            order,
            [(Product::Codex, "x2"), (Product::Omp, "o1"), (Product::Pi, "p1"), (Product::Claude, "c1"), (Product::Codex, "x1")]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_cut_off_or_huge_is_read_as_far_as_it_goes() {
        let dir = folder("cut");
        let now = SystemTime::now();
        let path = dir.join("big.jsonl");
        let mut file = File::create(&path).unwrap();
        // A line that is longer than what is read of a file, then a good one that is after it.
        writeln!(file, "{}", "x".repeat(HEAD as usize + 10)).unwrap();
        writeln!(file, r#"{{"type":"user","cwd":"/w/app","message":{{"content":"never read"}}}}"#).unwrap();
        file.set_modified(now).unwrap();
        assert_eq!(head_lines(&path, HEAD).unwrap().len(), 0);
        // A last line that has no end is one that is being written.
        let path = dir.join("open.jsonl");
        std::fs::write(&path, "{\"a\":1}\n{\"b\":").unwrap();
        assert_eq!(head_lines(&path, HEAD).unwrap(), ["{\"a\":1}\n"]);
        assert!(head_lines(&dir.join("none.jsonl"), HEAD).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_session_is_told_by_how_long_ago_and_heard_by_the_clock_of_the_one_who_hears() {
        let now = SystemTime::now();
        let past = Past {
            product: Product::Claude,
            id: "a1-b2".into(),
            title: "fix the build".into(),
            cwd: PathBuf::from("/work/app"),
            at: now - Duration::from_secs(90),
            file: None,
            archived: false,
            named: false,
        };
        let told = past.told(now);
        assert_eq!(told.secs_ago, 90);
        let line = serde_json::to_string(&told).unwrap();
        assert_eq!(line, r#"{"product":"claude","id":"a1-b2","title":"fix the build","cwd":"/work/app","secs_ago":90}"#);
        // Heard by a computer whose clock is far from the other's, it is still 90 seconds ago.
        let there = now + Duration::from_secs(3600);
        let heard = serde_json::from_str::<Told>(&line).unwrap().past(there);
        assert_eq!(heard.at, there - Duration::from_secs(90));
        assert_eq!((heard.product, heard.id.as_str(), heard.cwd.as_path()), (Product::Claude, "a1-b2", Path::new("/work/app")));
        // One that was written to after what the clock says is now is not before the epoch.
        let ahead = Past { at: now + Duration::from_secs(10), ..past };
        assert_eq!(ahead.told(now).secs_ago, 0);
    }

    #[test]
    fn a_recap_is_the_first_sentence_of_the_last_thing_said_and_not_the_markup_round_it() {
        assert_eq!(
            recap_of("I fixed the failing test in the parser. It now passes, and so does the rest."),
            Some("I fixed the failing test in the parser.".to_string())
        );
        // A short start is not a sentence; "e.g." and numbers are not ends of one.
        assert_eq!(recap_of("All set. The tests pass now."), Some("All set. The tests pass now.".to_string()));
        assert_eq!(recap_of("Version 1.2 is out for review"), Some("Version 1.2 is out for review".to_string()));
        // Headings, bullets, fences and blank lines are skipped for the first words.
        assert_eq!(
            recap_of("\n\n## Summary\n- Renamed the module and updated its callers.\n- More"),
            Some("Renamed the module and updated its callers.".to_string())
        );
        // Only a heading: that is what there is.
        assert_eq!(recap_of("## Summary"), Some("Summary".to_string()));
        assert_eq!(recap_of("```\n```\n* Renamed the module and updated its callers. More."), Some("Renamed the module and updated its callers.".to_string()));
        assert_eq!(recap_of(""), None);
        assert_eq!(recap_of("  \n ``` \n--"), None);
        let long = "word ".repeat(80);
        let recap = recap_of(&long).unwrap();
        assert_eq!(recap.chars().count(), RECAP);
        assert!(recap.ends_with('\u{2026}'));
        // A line that asks, and a colon that leads to a list.
        assert_eq!(recap_of("Which of the two do you want to keep? The old one stays."), Some("Which of the two do you want to keep?".to_string()));
        assert_eq!(recap_of("Here is what changed in the build:\n- a\n- b"), Some("Here is what changed in the build".to_string()));
    }

    #[test]
    fn what_a_claude_session_used_is_counted_once_for_each_message_and_it_ended_with_the_last_words() {
        let dir = folder("digest-claude");
        let now = SystemTime::now();
        let assistant = |id: &str, request: &str, tokens: [u64; 4], content: &str, extra: &str| {
            format!(
                r#"{{"type":"assistant","requestId":"{request}"{extra},"message":{{"id":"{id}","role":"assistant","content":{content},"usage":{{"input_tokens":{},"output_tokens":{},"cache_creation_input_tokens":{},"cache_read_input_tokens":{}}}}}}}"#,
                tokens[0], tokens[1], tokens[2], tokens[3]
            )
        };
        let path = dir.join("one.jsonl");
        write(
            &path,
            &[
                r#"{"type":"user","cwd":"/w/app","message":{"role":"user","content":"the word \"usage\" is not a message"}}"#,
                // The first message is written twice: as it began, and as it ended.
                &assistant("m1", "r1", [10, 1, 100, 1000], r#"[{"type":"text","text":"Looking at it."}]"#, ""),
                &assistant("m1", "r1", [10, 120, 100, 1000], r#"[{"type":"tool_use","name":"Read"}]"#, ""),
                &assistant("m2", "r2", [5, 30, 0, 2000], r#"[{"type":"thinking","thinking":"hm"},{"type":"text","text":"I fixed the failing test in the parser. More on that below."}]"#, ""),
                // A helper's message counts for what it used, and is not how it ended.
                &assistant("m3", "r3", [7, 70, 0, 500], r#"[{"type":"text","text":"Helper says something else entirely."}]"#, r#","isSidechain":true"#),
                r#"{"type":"system","note":"no usage here"}"#,
            ],
            3600,
            now,
        );
        let past = Past {
            product: Product::Claude,
            id: "one".into(),
            title: "t".into(),
            cwd: PathBuf::from("/w/app"),
            at: now,
            file: Some(path.clone()),
            archived: false,
            named: false,
        };
        let digest = digest(&past).unwrap();
        // fresh: (10 + 100) + (5 + 0) + (7 + 0); out: 120 + 30 + 70; cached: 1000 + 2000 + 500.
        assert_eq!(digest.usage, Some(Usage { fresh: 122, out: 220, cached: 3500, ..Default::default() }));
        assert_eq!(digest.usage.unwrap().total(), 342);
        assert_eq!(digest.recap.as_deref(), Some("I fixed the failing test in the parser."));
        // The same file is not read again, and one that grew is.
        let again = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, format!("{again}{}\n", assistant("m4", "r4", [1, 2, 0, 0], r#"[{"type":"text","text":"Done for now."}]"#, ""))).unwrap();
        let grown = self::digest(&past).unwrap();
        assert_eq!(grown.usage, Some(Usage { fresh: 123, out: 222, cached: 3500, ..Default::default() }));
        assert_eq!(grown.recap.as_deref(), Some("Done for now."));
        // A session that is not on this computer, or is gone, has none.
        assert_eq!(self::digest(&Past { file: None, ..past.clone() }), None);
        assert_eq!(self::digest(&Past { file: Some(dir.join("none.jsonl")), ..past }), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_claude_message_that_says_how_long_its_cache_writes_are_kept_has_them_counted_apart() {
        let used = |usage: &str| claude_used(&serde_json::from_str(usage).unwrap());
        // The shape that Claude Code writes now: the single count and, beside it, the same count split by how long it is kept.
        assert_eq!(
            used(r#"{"input_tokens":12,"cache_creation_input_tokens":1500,"cache_read_input_tokens":40000,"cache_creation":{"ephemeral_5m_input_tokens":300,"ephemeral_1h_input_tokens":1200},"output_tokens":250,"service_tier":"standard"}"#),
            Usage { fresh: 1512, out: 250, cached: 40_000, wrote_5m: 300, wrote_1h: 1200 }
        );
        // An older file has only the single count: it is given, as it always was, and no part of it is said to be kept for a time.
        assert_eq!(
            used(r#"{"input_tokens":12,"cache_creation_input_tokens":1500,"cache_read_input_tokens":40000,"output_tokens":250}"#),
            Usage { fresh: 1512, out: 250, cached: 40_000, ..Default::default() }
        );
        // A split with no count beside it is the count, and one key of it alone says the other is none.
        assert_eq!(
            used(r#"{"input_tokens":1,"cache_creation":{"ephemeral_1h_input_tokens":700}}"#),
            Usage { fresh: 701, wrote_1h: 700, ..Default::default() }
        );
        // A count that is more than its split keeps the rest as given and unsplit; a split that is more than its count is the count.
        assert_eq!(
            used(r#"{"cache_creation_input_tokens":1000,"cache_creation":{"ephemeral_5m_input_tokens":300}}"#),
            Usage { fresh: 1000, wrote_5m: 300, ..Default::default() }
        );
        assert_eq!(
            used(r#"{"cache_creation_input_tokens":10,"cache_creation":{"ephemeral_5m_input_tokens":25,"ephemeral_1h_input_tokens":5}}"#),
            Usage { fresh: 30, wrote_5m: 25, wrote_1h: 5, ..Default::default() }
        );
        // A split that is not an object, or a number that is not one, is none; nothing is added up past the end of the number.
        assert_eq!(used(r#"{"input_tokens":3,"cache_creation":"5m","cache_creation_input_tokens":"x"}"#), Usage { fresh: 3, ..Default::default() });
        let huge = used(r#"{"input_tokens":18446744073709551615,"cache_creation":{"ephemeral_5m_input_tokens":18446744073709551615,"ephemeral_1h_input_tokens":18446744073709551615}}"#);
        assert_eq!((huge.fresh, huge.wrote_5m, huge.wrote_1h), (u64::MAX, u64::MAX, u64::MAX));
    }

    #[test]
    fn what_a_claude_session_wrote_to_its_cache_is_counted_apart_by_how_long_and_still_in_fresh() {
        let dir = folder("digest-claude-writes");
        let now = SystemTime::now();
        let assistant = |id: &str, usage: &str| {
            format!(r#"{{"type":"assistant","requestId":"r-{id}","message":{{"id":"{id}","model":"claude-sonnet-4-6","role":"assistant","content":[{{"type":"text","text":"ok"}}],"usage":{usage}}}}}"#)
        };
        let path = dir.join("two.jsonl");
        let first = r#"{"input_tokens":10,"output_tokens":5,"cache_read_input_tokens":100,"cache_creation_input_tokens":500,"cache_creation":{"ephemeral_5m_input_tokens":200,"ephemeral_1h_input_tokens":300}}"#;
        // The first message is written twice, as it began and as it ended, and is counted once; the second is from a file that has only
        // the single count.
        write(
            &path,
            &[
                r#"{"type":"user","cwd":"/w/app","message":{"role":"user","content":"hello"}}"#,
                &assistant("m1", first),
                &assistant("m1", first),
                &assistant("m2", r#"{"input_tokens":4,"output_tokens":2,"cache_read_input_tokens":0,"cache_creation_input_tokens":60}"#),
            ],
            3600,
            now,
        );
        let past = Past {
            product: Product::Claude,
            id: "two".into(),
            title: "t".into(),
            cwd: PathBuf::from("/w/app"),
            at: now,
            file: Some(path),
            archived: false,
            named: false,
        };
        let digest = digest(&past).unwrap();
        // fresh: (10 + 500) + (4 + 60). The 500 that are split are in it, so that the count of tokens is what it was, and so are the 60
        // that are not, unsplit.
        let all = Usage { fresh: 574, out: 7, cached: 100, wrote_5m: 200, wrote_1h: 300 };
        assert_eq!(digest.usage, Some(all));
        assert_eq!(digest.usage.unwrap().total(), 581);
        assert_eq!(digest.models, vec![ByModel { model: Some("claude-sonnet-4-6".into()), usage: all }]);
        // A day's total of sessions adds the parts up as it adds the rest, and says them to another computer only where there are some.
        let mut sum = Usage::default();
        sum.add(all);
        sum.add(Usage { fresh: 1, ..Default::default() });
        assert_eq!(sum, Usage { fresh: 575, out: 7, cached: 100, wrote_5m: 200, wrote_1h: 300 });
        assert_eq!(serde_json::to_string(&Usage { fresh: 5, out: 1, cached: 0, ..Default::default() }).unwrap(), r#"{"fresh":5,"out":1,"cached":0}"#);
        assert_eq!(serde_json::from_str::<Usage>(r#"{"fresh":5,"out":1,"cached":0}"#).unwrap(), Usage { fresh: 5, out: 1, cached: 0, ..Default::default() });
        assert_eq!(serde_json::from_str::<Usage>(&serde_json::to_string(&sum).unwrap()).unwrap(), sum);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_codex_session_used_is_the_last_total_it_gave_and_it_ended_with_its_last_message() {
        let dir = folder("digest-codex");
        let now = SystemTime::now();
        let total = |input: u64, cached: u64, out: u64| {
            format!(
                r#"{{"type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{input},"cached_input_tokens":{cached},"cache_write_input_tokens":0,"output_tokens":{out},"reasoning_output_tokens":9,"total_tokens":{}}},"last_token_usage":{{"input_tokens":1}}}}}}}}"#,
                input + out
            )
        };
        let said = |words: &str| format!(r#"{{"type":"event_msg","payload":{{"type":"agent_message","message":"{words}"}}}}"#);
        let path = dir.join("rollout-1.jsonl");
        write(
            &path,
            &[
                r#"{"type":"session_meta","payload":{"id":"c1","cwd":"/w/app"}}"#,
                &said("Looking into it."),
                &total(1000, 400, 50),
                &said("Renamed the helper and updated the two callers. Tests pass."),
                r#"{"type":"event_msg","payload":{"type":"token_count","info":null}}"#,
                &total(5000, 3000, 300),
            ],
            3600,
            now,
        );
        let past = Past { product: Product::Codex, id: "c1".into(), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path), archived: false, named: false };
        let digest = digest(&past).unwrap();
        assert_eq!(digest.usage, Some(Usage { fresh: 2000, out: 300, cached: 3000, ..Default::default() }));
        assert_eq!(digest.recap.as_deref(), Some("Renamed the helper and updated the two callers."));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_an_omp_session_used_is_what_its_messages_added_up_to() {
        let dir = folder("digest-omp");
        let now = SystemTime::now();
        let path = dir.join("1_o1.jsonl");
        write(
            &path,
            &[
                r#"{"type":"session","id":"o1","cwd":"/w/app"}"#,
                r#"{"type":"message","message":{"role":"user","content":[{"type":"text","text":"do it"}]}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Started."}],"usage":{"input":100,"output":10,"cacheRead":500,"cacheWrite":20,"totalTokens":630}}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Finished the rename in all the files."}],"usage":{"input":200,"output":40,"cacheRead":700,"cacheWrite":0,"totalTokens":940}}}"#,
            ],
            3600,
            now,
        );
        let past = Past { product: Product::Omp, id: "o1".into(), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path), archived: false, named: false };
        let digest = digest(&past).unwrap();
        // The 20 tokens that omp says it wrote to the cache are in the fresh ones, and are a write of five minutes (b1446).
        assert_eq!(digest.usage, Some(Usage { fresh: 320, out: 50, cached: 1200, wrote_5m: 20, ..Default::default() }));
        assert_eq!(digest.recap.as_deref(), Some("Finished the rename in all the files."));
        // A session that said nothing that counts has no usage, and a recap only if it was said.
        let empty = dir.join("2_o2.jsonl");
        write(&empty, &[r#"{"type":"session","id":"o2","cwd":"/w/app"}"#], 3600, now);
        let nothing = self::digest(&Past { file: Some(empty), ..past }).unwrap();
        assert_eq!(nothing, Digest::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_a_pi_session_used_is_read_as_omps_is_and_has_no_title_line_before_the_header() {
        let dir = folder("digest-pi");
        let now = SystemTime::now();
        let path = dir.join("1_p1.jsonl");
        write(
            &path,
            &[
                &pi_header("p1", "/w/app"),
                &pi_asked("do it"),
                r#"{"type":"message","id":"a","parentId":"m1","message":{"role":"assistant","content":[{"type":"text","text":"Started."}],"usage":{"input":100,"output":10,"cacheRead":500,"cacheWrite":20,"totalTokens":630,"cost":{"input":0.1,"output":0.2,"cacheRead":0,"cacheWrite":0,"total":0.3}}}}"#,
                r#"{"type":"message","id":"b","parentId":"a","message":{"role":"assistant","content":[{"type":"text","text":"Finished the rename in all the files."}],"usage":{"input":200,"output":40,"cacheRead":700,"cacheWrite":0,"totalTokens":940}}}"#,
            ],
            3600,
            now,
        );
        let past = Past { product: Product::Pi, id: "p1".into(), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path), archived: false, named: false };
        let digest = digest(&past).unwrap();
        // The same 20 written tokens as in omp's, pi's lines being omp's (b1446).
        assert_eq!(digest.usage, Some(Usage { fresh: 320, out: 50, cached: 1200, wrote_5m: 20, ..Default::default() }));
        assert_eq!(digest.recap.as_deref(), Some("Finished the rename in all the files."));
        // A session that said nothing that counts has none.
        let empty = dir.join("2_p2.jsonl");
        write(&empty, &[&pi_header("p2", "/w/app")], 3600, now);
        assert_eq!(self::digest(&Past { file: Some(empty), ..past }).unwrap(), Digest::default());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A line of an Omp session that says what a message used, with `pad` in its text.
    fn used_line(pad: &str, out: u64) -> String {
        format!(
            r#"{{"type":"message","message":{{"role":"assistant","content":[{{"type":"text","text":"{pad}"}}],"usage":{{"input":100,"output":{out},"cacheRead":0,"cacheWrite":0}}}}}}"#
        )
    }

    /// A line of exactly `len` bytes (without its newline) that says what a message used.
    fn used_line_of(len: usize, out: u64) -> String {
        used_line(&"x".repeat(len - used_line("", out).len()), out)
    }

    /// What the lines of an Omp session add up to when the ones of more than `most` bytes are let go of, and how many were.
    fn digest_of(text: &[u8], most: usize) -> Option<(Digest, usize)> {
        digest_lines(Product::Omp, std::io::Cursor::new(text), most)
    }

    /// What was used by the lines that were read (the sum of what each said it used) and how many were let go of.
    fn outs(text: &[u8], most: usize) -> Option<(Option<u64>, usize)> {
        digest_of(text, most).map(|(digest, let_go)| (digest.usage.map(|usage| usage.out), let_go))
    }

    #[test]
    fn a_line_of_more_than_the_bound_is_let_go_of_and_counted_in_the_middle_at_the_start_at_the_end_and_with_no_newline() {
        let most = 1000;
        let (first, last) = (used_line("Started.", 10), used_line("Finished.", 40));
        let long = used_line_of(most + 1, 7000);
        // These lines say no model, so all that they used is other.
        let both = Digest { usage: Some(Usage { fresh: 200, out: 50, cached: 0, ..Default::default() }), models: vec![part(None, 200, 50, 0)], recap: Some("Finished.".to_string()), cost_nanos: 0 };
        // Lines that are not long are read as they were: none is let go of.
        assert_eq!(digest_of(format!("{first}\n{last}\n").as_bytes(), most), Some((both.clone(), 0)));
        // The long one changes nothing wherever it is: it said it used 7,000, and that is not in what the session used.
        for (what, text) in [
            ("in the middle", format!("{first}\n{long}\n{last}\n")),
            ("at the start", format!("{long}\n{first}\n{last}\n")),
            ("at the end", format!("{first}\n{last}\n{long}\n")),
            ("as the last, with no newline", format!("{first}\n{last}\n{long}")),
        ] {
            assert_eq!(digest_of(text.as_bytes(), most), Some((both.clone(), 1)), "{what}");
        }
        // Nothing but a long line is a session that used nothing, and one that is empty is that too.
        assert_eq!(digest_of(long.as_bytes(), most), Some((Digest::default(), 1)));
        assert_eq!(digest_of(b"", most), Some((Digest::default(), 0)));
        // Lines of agents that have none to read are no business of this: there is nothing to read them with.
        assert_eq!(digest_lines(Product::Cursor, std::io::Cursor::new(first.as_bytes()), most), None);
    }

    #[test]
    fn a_line_of_the_bound_is_read_and_one_of_a_byte_more_is_not_with_its_newline_or_without() {
        let most = 1000;
        let (exactly, over) = (used_line_of(most, 10), used_line_of(most + 1, 20));
        assert_eq!((exactly.len(), over.len()), (most, most + 1));
        assert_eq!(outs(format!("{exactly}\n").as_bytes(), most), Some((Some(10), 0)));
        assert_eq!(outs(format!("{over}\n").as_bytes(), most), Some((None, 1)));
        // The last line, with no newline, is one that is being written: it is not read, and it is not long either, unless it is.
        assert_eq!(outs(exactly.as_bytes(), most), Some((None, 0)));
        assert_eq!(outs(over.as_bytes(), most), Some((None, 1)));
        // Long ones in a row, and between the others, each let go of and counted.
        let text = format!("{over}\n{over}\n{exactly}\n{over}\n{exactly}\n");
        assert_eq!(outs(text.as_bytes(), most), Some((Some(20), 3)));
    }

    #[test]
    fn a_line_of_hundreds_of_megabytes_is_read_through_and_not_held_and_one_that_is_not_utf8_is_let_go_of_as_well() {
        let most = 1000;
        let (first, last) = (used_line("Started.", 10), used_line("Finished.", 40));
        // Three hundred MB of one line, from a reader that has only what it is asked for, between two that are as they should be.
        let huge = std::io::repeat(b'x').take(300 << 20);
        let text = std::io::Cursor::new(format!("{first}\n")).chain(huge).chain(std::io::Cursor::new(format!("\n{last}\n")));
        let (digest, let_go) = digest_lines(Product::Omp, BufReader::with_capacity(64 * 1024, text), most).unwrap();
        assert_eq!((digest.usage.map(|usage| usage.out), let_go), (Some(50), 1));
        // What it cost was a buffer of the reader: what is held did not grow with the line.
        let mut line = Vec::new();
        let rest = std::io::Cursor::new("\nz\n");
        let mut reader = BufReader::with_capacity(64 * 1024, std::io::repeat(b'y').take(300 << 20).chain(rest));
        assert_eq!(next_line(&mut reader, &mut line, most).unwrap(), Next::Long);
        assert!(line.is_empty() && line.capacity() < 64 * 1024, "{}", line.capacity());
        assert_eq!(next_line(&mut reader, &mut line, most).unwrap(), Next::Whole);
        assert_eq!(line, b"z\n");
        assert_eq!(next_line(&mut reader, &mut line, most).unwrap(), Next::End);
        // A line that is not text is no more than a line: read, if it is short, as the text it is with what is not marked, and let go
        // of, if it is long, without being looked at.
        let mut bytes = format!("{first}\n").into_bytes();
        bytes.extend(std::iter::repeat_n(0xff_u8, most * 3));
        bytes.extend(b"\n\xff\xfe not text\n");
        bytes.extend(format!("{last}\n").bytes());
        assert_eq!(outs(&bytes, most), Some((Some(50), 1)));
    }

    #[test]
    fn a_file_with_a_line_of_more_than_the_bound_in_it_has_what_the_others_add_up_to_and_any_bound_is_safe() {
        let dir = folder("digest-long-line");
        let now = SystemTime::now();
        let path = dir.join("1_o1.jsonl");
        let (first, last) = (used_line("Started.", 10), used_line("Finished the rename in all the files.", 40));
        let long = used_line_of(MOST_LINE + 1, 9000);
        write(&path, &[r#"{"type":"session","id":"o1","cwd":"/w/app"}"#, &first, &long, &last], 3600, now);
        let past = Past { product: Product::Omp, id: "o1".into(), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path.clone()), archived: false, named: false };
        let digest = digest(&past).unwrap();
        assert_eq!(digest.usage, Some(Usage { fresh: 200, out: 50, cached: 0, ..Default::default() }));
        assert_eq!(digest.recap.as_deref(), Some("Finished the rename in all the files."));
        assert_eq!(digest_file(Product::Omp, &path), Some(digest));
        // Whatever the bound is, it reads: none at all, a byte, and as many as there can be do not overflow or panic.
        let text = format!("{first}\n\n{last}\n");
        assert_eq!(outs(text.as_bytes(), usize::MAX), Some((Some(50), 0)));
        assert_eq!(outs(text.as_bytes(), usize::MAX - 1), Some((Some(50), 0)));
        assert_eq!(outs(text.as_bytes(), 0), Some((None, 2)));
        assert_eq!(outs(text.as_bytes(), 1), Some((None, 2)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_sessions_used_is_told_to_another_computer_by_how_long_ago_and_heard_by_its_clock() {
        let dir = folder("used-told");
        let now = SystemTime::now();
        let (app, site) = (PathBuf::from("/w/app"), PathBuf::from("/w/site"));
        let homes = homes_in(&dir);
        let session = |root: &Path, id: &str, age: u64, said: &str, out: u64| {
            let cwd = root.to_str().unwrap();
            let asked = format!(r#"{{"type":"user","cwd":"{cwd}","message":{{"role":"user","content":"do it"}}}}"#);
            let answered = format!(
                r#"{{"type":"assistant","cwd":"{cwd}","requestId":"r-{id}","message":{{"id":"m-{id}","role":"assistant","content":[{{"type":"text","text":"{said}"}}],"usage":{{"input_tokens":300,"output_tokens":{out},"cache_creation_input_tokens":0,"cache_read_input_tokens":5000}}}}}}"#
            );
            let file = homes.claude.join("projects").join(claude_folder(root)).join(format!("{id}.jsonl"));
            write(&file, &[&asked, &answered], age, now);
        };
        session(&app, "aaaa-1", 3600, "Refactored the parser. Added three tests.", 2100);
        session(&app, "bbbb-2", 3 * 86_400, "Renamed the thing everywhere.", 400);
        session(&site, "cccc-3", 7200, "Fixed the build.", 50);
        // A file that has nothing of the kind in it says nothing, and is left out.
        write(
            &homes.claude.join("projects").join(claude_folder(&app)).join("dddd-4.jsonl"),
            &[r#"{"type":"user","cwd":"/w/app","message":{"role":"user","content":"hello"}}"#],
            60,
            now,
        );

        let told = used_in(&homes, &[app.clone(), site.clone()], 10, None, now);
        let by_id = |id: &str| told.iter().find(|row| row.id == id).unwrap_or_else(|| panic!("{id} in {told:?}"));
        assert_eq!(told.len(), 3, "{told:?}");
        let first = by_id("aaaa-1");
        assert_eq!((first.root.as_str(), first.product), ("/w/app", Product::Claude));
        assert_eq!(first.usage, Some(Usage { fresh: 300, out: 2100, cached: 5000, ..Default::default() }));
        assert_eq!(first.recap.as_deref(), Some("Refactored the parser."));
        assert!((3599..=3601).contains(&first.secs_ago), "{}", first.secs_ago);
        assert_eq!(by_id("cccc-3").root, "/w/site");
        // Only what was at work within a time.
        let lately = used_in(&homes, &[app.clone(), site.clone()], 10, Some(Duration::from_secs(2 * 86_400)), now);
        let ids: Vec<&str> = lately.iter().map(|row| row.id.as_str()).collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&"aaaa-1") && ids.contains(&"cccc-3"), "{ids:?}");
        // The newest so many of a project are looked at: the newest of it has nothing in it, and is left out.
        assert!(used_in(&homes, std::slice::from_ref(&app), 1, None, now).is_empty());
        let newest_two: Vec<String> = used_in(&homes, std::slice::from_ref(&app), 2, None, now).into_iter().map(|row| row.id).collect();
        assert_eq!(newest_two, ["aaaa-1"]);

        // It goes over the wire as it is, and a row that says no more than that it is there is still one.
        let line = serde_json::to_string(first).unwrap();
        assert_eq!(serde_json::from_str::<UsedTold>(&line).unwrap(), *first);
        let bare: UsedTold = serde_json::from_str(r#"{"root":"/w/app","product":"codex","id":"x","secs_ago":5}"#).unwrap();
        assert_eq!((bare.usage, bare.recap.clone()), (None, None));
        assert!(bare.used(now).is_none());

        // Heard on another clock: how long ago it was is kept, and it is counted on the day that was.
        let heard = UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
        let rows: Vec<Used> = told.iter().filter_map(|row| row.used(heard)).collect();
        assert_eq!(rows.len(), 3);
        let spend = spend(&rows, heard, 0, 7);
        assert_eq!(spend.sessions, 3);
        // The two that ended an hour or two ago are today's, and the one of three days ago is not.
        assert_eq!(spend.today().total(), 300 + 2100 + 300 + 50);
        assert_eq!(spend.days[3].total(), 300 + 400);
        assert_eq!(spend.projects[0].0, Path::new("/w/app"));
        // What was read of it is what the sessions' panel holds of a session.
        assert_eq!(first.digest(), Digest { usage: first.usage, models: first.models.clone(), recap: first.recap.clone(), cost_nanos: first.cost_nanos });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_was_used_is_counted_by_day_and_by_project() {
        let day = 86_400;
        // Noon UTC on a day, on a clock that is two hours ahead.
        let now = UNIX_EPOCH + Duration::from_secs(20_000 * day + 12 * 3600);
        let ago = |secs: u64| now - Duration::from_secs(secs);
        let used = |product, root: &str, at, fresh, out| Used {
            product,
            root: root.into(),
            at,
            usage: Usage { fresh, out, cached: 5, ..Default::default() },
            models: Vec::new(),
            cost_nanos: 0,
        };
        let rows = [
            used(Product::Claude, "/w/app", ago(60), 1000, 100),
            used(Product::Codex, "/w/app", ago(3600), 200, 50),
            used(Product::Claude, "/w/site", ago(day + 3600), 400, 40),
            used(Product::Omp, "/w/app", ago(3 * day), 10, 1),
            // Too old to count.
            used(Product::Claude, "/w/old", ago(30 * day), 9_999, 9_999),
            // Nothing in it: it is a session, and is no project's use.
            used(Product::Claude, "/w/none", ago(60), 0, 0),
        ];
        let spend = spend(&rows, now, 2 * 3600, 7);
        assert_eq!(spend.days.len(), 7);
        assert_eq!(spend.sessions, 5);
        assert_eq!(spend.today().claude.total(), 1100);
        assert_eq!(spend.today().codex.total(), 250);
        assert_eq!(spend.today().total(), 1350);
        assert_eq!(spend.days[1].total(), 440);
        assert_eq!(spend.days[2].total(), 0);
        assert_eq!(spend.days[3].total(), 11);
        assert_eq!(spend.all().total(), 1350 + 440 + 11);
        // The cache is told apart, and added up too.
        assert_eq!(spend.today().claude.cached, 10);
        // The projects, the one that used most first; one that used nothing is not one.
        let names: Vec<&str> = spend.projects.iter().map(|(root, _)| root.to_str().unwrap()).collect();
        assert_eq!(names, ["/w/app", "/w/site"]);
        assert_eq!(spend.projects[0].1.total(), 1361);
        // A day is one on the clock of the computer: an hour before its midnight is still yesterday on a
        // clock that is behind, and is today on one that is ahead.
        let late = [used(Product::Claude, "/w/app", UNIX_EPOCH + Duration::from_secs(20_000 * day + 23 * 3600 + 1800), 7, 0)];
        let at_midnight_utc = UNIX_EPOCH + Duration::from_secs(20_001 * day + 600);
        assert_eq!(spend_of(&late, at_midnight_utc, 0).days[1].total(), 7);
        assert_eq!(spend_of(&late, at_midnight_utc, 2 * 3600).days[0].total(), 7);
        // A clock a little ahead of this one is today, not a day to come.
        let ahead = [used(Product::Claude, "/w/app", now + Duration::from_secs(600), 3, 0)];
        assert_eq!(spend_of(&ahead, now, 0).today().total(), 3);
        assert!(spend_of(&[], now, 0).projects.is_empty());
        // Day 20,000 was a Friday (4 October 2024), and the day before it a Thursday.
        assert_eq!(spend.weekday(0), 5);
        assert_eq!(spend.weekday(1), 4);
        assert_eq!(spend.weekday(6), 6);
        // The offset of this computer is a whole number of quarters of an hour, whatever it is.
        assert_eq!(utc_offset(SystemTime::now()) % 900, 0);
    }

    fn spend_of(rows: &[Used], now: SystemTime, offset: i64) -> Spend {
        spend(rows, now, offset, 7)
    }

    /// The first and the last times that the clock holds, and the day that `spend` counts a session on (b165). The clock keeps plain 64-bit
    /// seconds, and a file system that does too can be set to any of them by hand: `secs + offset` wrapped within `offset` seconds of
    /// `i64::MAX`, and the negation of a time exactly 2^63 seconds before 1970 is no number, so a test build panicked and a release build
    /// counted the session on a day so far off that it was left out. Whatever the time, its day is one that is far away and nothing else.
    // Its subject is the edge of a clock of plain 64-bit seconds. A Windows clock counts 100 ns from 1601 and ends in the year 30828, so
    // i64::MAX seconds after 1970 is no time there, and the edge that a Windows clock has is not the one that this test names.
    #[cfg(unix)]
    #[test]
    fn a_file_time_at_the_edge_of_the_clock_is_a_far_day_and_neither_a_wrap_nor_a_panic() {
        let day = 86_400u64;
        let now = UNIX_EPOCH + Duration::from_secs(20_000 * day + 12 * 3600);
        let row = |at: SystemTime| Used {
            product: Product::Claude,
            root: "/w/app".into(),
            at,
            usage: Usage { fresh: 5, out: 1, cached: 0, ..Default::default() },
            models: Vec::new(),
            cost_nanos: 0,
        };
        // The ordinary days stay what they were: today, yesterday, and a time before 1970 by a few days (a day with a negative number).
        let ordinary = spend(&[row(now), row(now - Duration::from_secs(day)), row(UNIX_EPOCH - Duration::from_secs(3 * day))], now, 0, 30_000);
        assert_eq!((ordinary.today, ordinary.sessions), (20_000, 3));
        assert_eq!((ordinary.days[0].total(), ordinary.days[1].total(), ordinary.days[20_003].total()), (6, 6, 6));
        // A time ahead of this one is today, as a clock a little ahead is, however far ahead; one far behind is left out.
        let last = UNIX_EPOCH.checked_add(Duration::from_secs(i64::MAX as u64)).expect("the clock holds i64::MAX seconds");
        let mut ahead = vec![("the last second", last), ("an hour before it", last - Duration::from_secs(3600))];
        let mut behind = Vec::new();
        match UNIX_EPOCH.checked_sub(Duration::from_secs(i64::MAX as u64)) {
            Some(at) => {
                behind.push(("the first but one second", at));
                match at.checked_sub(Duration::from_secs(1)) {
                    Some(first) => behind.push(("the first second, 2^63 before 1970", first)),
                    None => eprintln!("SKIPPED: this clock does not hold 2^63 seconds before 1970; the first but one is the farthest here"),
                }
            }
            None => eprintln!("SKIPPED: this clock does not hold i64::MAX seconds before 1970"),
        }
        ahead.push(("a billion years on", UNIX_EPOCH + Duration::from_secs(1 << 55)));
        for offset in [0, 1, 14 * 3600, -12 * 3600, 86_400, -86_400] {
            for (what, at) in &ahead {
                let got = spend(&[row(*at)], now, offset, 7);
                assert_eq!((got.sessions, got.days[0].total()), (1, 6), "{what}, offset {offset}");
            }
            for (what, at) in &behind {
                assert_eq!(spend(&[row(*at)], now, offset, 7).sessions, 0, "{what}, offset {offset}");
            }
        }
        // An offset that no clock has is no more a wrap: the call comes back, and says no more than one session for one row.
        for offset in [i64::MAX, i64::MAX - 1, i64::MIN, i64::MIN + 1] {
            for (what, at) in ahead.iter().chain(&behind) {
                assert!(spend(&[row(*at)], now, offset, 7).sessions <= 1, "{what}, offset {offset}");
            }
            assert!(spend(&[row(now)], now, offset, 7).sessions <= 1, "now, offset {offset}");
        }
    }

    #[test]
    fn what_it_cost_is_said_only_with_every_price_it_needs() {
        use crate::config::Price;
        let claude = Price { fresh: 3.0, out: 15.0, cached: 0.3 };
        let codex = Price { fresh: 1.0, out: 10.0, cached: 0.1 };
        let mut kinds = Kinds::default();
        kinds.add(Product::Claude, Usage { fresh: 1_000_000, out: 100_000, cached: 2_000_000, ..Default::default() });
        // 1M new at 3, 0.1M written at 15, 2M cached at 0.3.
        let cost = kinds.cost([Some(claude), None, None]).unwrap();
        assert!((cost - (3.0 + 1.5 + 0.6)).abs() < 1e-9, "{cost}");
        // Another agent was used, and has no price: no amount, rather than part of one.
        kinds.add(Product::Codex, Usage { fresh: 500_000, out: 0, cached: 0, ..Default::default() });
        assert_eq!(kinds.cost([Some(claude), None, None]), None);
        let cost = kinds.cost([Some(claude), Some(codex), None]).unwrap();
        assert!((cost - (5.1 + 0.5)).abs() < 1e-9, "{cost}");
        // Nothing used, nothing to say; no price needed for an agent that was not used.
        assert_eq!(Kinds::default().cost([None, None, None]), None);
        assert_eq!(kinds.total(), 1_600_000);
    }

    #[test]
    fn what_pi_used_is_counted_with_the_rest_and_has_no_price_to_be_given_yet() {
        use crate::config::Price;
        let now = UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
        let used = |product, root: &str, secs: u64, fresh, out| Used {
            product,
            root: root.into(),
            at: now - Duration::from_secs(secs),
            usage: Usage { fresh, out, cached: 5, ..Default::default() },
            models: Vec::new(),
            cost_nanos: 0,
        };
        let rows = [used(Product::Pi, "/w/app", 60, 100, 20), used(Product::Omp, "/w/app", 120, 10, 1), used(Product::Pi, "/w/site", 90, 7, 3)];
        let spend = spend(&rows, now, 0, 7);
        assert_eq!(spend.sessions, 3);
        assert_eq!((spend.today().pi.total(), spend.today().omp.total()), (130, 11));
        assert_eq!(spend.today().total(), 141);
        assert_eq!(spend.all().pi, Usage { fresh: 107, out: 23, cached: 10, ..Default::default() });
        let projects: Vec<(&str, u64)> = spend.projects.iter().map(|(root, kinds)| (root.to_str().unwrap(), kinds.pi.total())).collect();
        assert_eq!(projects, [("/w/app", 120), ("/w/site", 10)]);
        // When pi has no recorded cost_nanos, it falls back to prices[2] just like omp.
        let price = Price { fresh: 1.0, out: 1.0, cached: 0.0 };
        assert_eq!(spend.today().cost([Some(price), Some(price), None]), None);
        let cost = spend.today().cost([Some(price), Some(price), Some(price)]).unwrap();
        assert!((cost - 0.000141).abs() < 1e-9, "expected 0.000141, got {cost}");
        let mut omp_only = Kinds::default();
        omp_only.add(Product::Omp, Usage { fresh: 1_000_000, out: 0, cached: 0, ..Default::default() });
        assert_eq!(omp_only.cost([None, None, Some(price)]), Some(1.0));
        let mut pi_only = Kinds::default();
        pi_only.add(Product::Pi, Usage { fresh: 1_000_000, out: 0, cached: 0, ..Default::default() });
        assert_eq!(pi_only.cost([None, None, Some(price)]), Some(1.0));
    }

    /// A line of Claude Code for an assistant message of `model` that used `tokens`: new input, output, written to the cache, read from it.
    fn claude_said(id: &str, model: Option<&str>, tokens: [u64; 4]) -> String {
        let model = model.map(|model| format!(r#""model":"{model}","#)).unwrap_or_default();
        format!(
            r#"{{"type":"assistant","requestId":"r-{id}","message":{{"id":"{id}",{model}"role":"assistant","content":[{{"type":"text","text":"ok"}}],"usage":{{"input_tokens":{},"output_tokens":{},"cache_creation_input_tokens":{},"cache_read_input_tokens":{}}}}}}}"#,
            tokens[0], tokens[1], tokens[2], tokens[3]
        )
    }

    /// A line of Codex that says how much the session used so far.
    fn codex_total(input: u64, cached: u64, out: u64) -> String {
        format!(
            r#"{{"type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{input},"cached_input_tokens":{cached},"output_tokens":{out},"total_tokens":{}}}}}}}}}"#,
            input + out
        )
    }

    /// A line of Codex that begins a turn on `model`.
    fn codex_turn(model: &str) -> String {
        format!(r#"{{"type":"turn_context","payload":{{"cwd":"/w/app","model":"{model}","effort":"high"}}}}"#)
    }

    /// A line of an omp or pi session for an assistant message that used some tokens, by `model` when it says.
    fn omp_said(model: Option<&str>, input: u64, output: u64, cache_read: u64, cache_write: u64) -> String {
        let model = model.map(|model| format!(r#""model":"{model}","#)).unwrap_or_default();
        format!(
            r#"{{"type":"message","message":{{"role":"assistant",{model}"content":[{{"type":"text","text":"ok"}}],"usage":{{"input":{input},"output":{output},"cacheRead":{cache_read},"cacheWrite":{cache_write}}}}}}}"#
        )
    }

    /// What the lines of a session of an agent add up to.
    fn digest_text(product: Product, lines: &[String]) -> Digest {
        digest_lines(product, std::io::Cursor::new(lines.join("\n") + "\n"), MOST_LINE).unwrap().0
    }

    fn part(model: Option<&str>, fresh: u64, out: u64, cached: u64) -> ByModel {
        ByModel { model: model.map(str::to_string), usage: Usage { fresh, out, cached, ..Default::default() } }
    }

    #[test]
    fn a_claude_session_is_told_by_the_model_of_each_message_and_the_rest_is_other() {
        let digest = digest_text(
            Product::Claude,
            &[
                claude_said("m1", Some("claude-sonnet-5-5"), [10, 1, 100, 1000]),
                // The same message again, further on: it is one message, counted as it ended.
                claude_said("m1", Some("claude-sonnet-5-5"), [10, 120, 100, 1000]),
                claude_said("m2", Some("claude-opus-4-6"), [5, 30, 0, 2000]),
                claude_said("m3", Some("claude-haiku-5-5"), [7, 70, 0, 500]),
                // A message that says no model, and the one that Claude Code writes for itself when there was none: both are
                // other, and neither is given a model that it was not.
                claude_said("m4", None, [1, 2, 3, 4]),
                claude_said("m5", Some("<synthetic>"), [1, 1, 0, 0]),
                // One that used nothing is no part of the session's.
                claude_said("m6", Some("claude-fable-5"), [0, 0, 0, 0]),
            ],
        );
        // Sorted by name, and what no model was said for is last.
        assert_eq!(
            digest.models,
            [
                part(Some("claude-haiku-5-5"), 7, 70, 500),
                part(Some("claude-opus-4-6"), 5, 30, 2000),
                part(Some("claude-sonnet-5-5"), 110, 120, 1000),
                part(None, 5, 3, 4),
            ]
        );
        // And the parts are all of it.
        assert_eq!(digest.usage, Some(Usage { fresh: 127, out: 223, cached: 3504, ..Default::default() }));
        // A session of one model, and one that says none at all.
        let one = digest_text(Product::Claude, &[claude_said("a", Some("claude-opus-4-6"), [3, 4, 5, 6])]);
        assert_eq!(one.models, [part(Some("claude-opus-4-6"), 8, 4, 6)]);
        let none = digest_text(Product::Claude, &[claude_said("a", None, [3, 4, 5, 6])]);
        assert_eq!(none.models, [part(None, 8, 4, 6)]);
        // A session that used nothing has no parts, as it has no usage.
        assert_eq!(digest_text(Product::Claude, &[]), Digest::default());
    }

    #[test]
    fn a_codex_session_is_told_by_the_model_each_turn_ran_on_from_what_it_added_to_the_totals() {
        let digest = digest_text(
            Product::Codex,
            &[
                r#"{"type":"session_meta","payload":{"id":"x","cwd":"/w/app"}}"#.to_string(),
                // Before any turn said its model: other.
                codex_total(1000, 400, 50),
                r#"{"type":"event_msg","payload":{"type":"token_count","info":null}}"#.to_string(),
                codex_turn("gpt-5-codex"),
                // 4000 more of input, of which 2600 were read from the cache, and 250 more written.
                codex_total(5000, 3000, 300),
                // The same total said again adds nothing.
                codex_total(5000, 3000, 300),
                codex_turn("gpt-5.1-codex-mini"),
                codex_total(6000, 3500, 400),
            ],
        );
        assert_eq!(
            digest.models,
            [part(Some("gpt-5-codex"), 1400, 250, 2600), part(Some("gpt-5.1-codex-mini"), 500, 100, 500), part(None, 600, 50, 400)]
        );
        // The last total is all of it, and the parts add up to it: 6000 - 3500 new, 400 written, 3500 read.
        assert_eq!(digest.usage, Some(Usage { fresh: 2500, out: 400, cached: 3500, ..Default::default() }));
        // A turn that comes back to a model that was used before adds to it.
        let back = digest_text(
            Product::Codex,
            &[codex_turn("a-1"), codex_total(100, 0, 10), codex_turn("b-2"), codex_total(300, 100, 30), codex_turn("a-1"), codex_total(450, 100, 40)],
        );
        assert_eq!(back.models, [part(Some("a-1"), 250, 20, 0), part(Some("b-2"), 100, 20, 100)]);
        // Counters that start over (a total that is less than the one before) are what the session was from there on, and the
        // parts still add up to the last total.
        let over = digest_text(Product::Codex, &[codex_turn("gpt-5-codex"), codex_total(8000, 1000, 200), codex_total(300, 0, 10)]);
        assert_eq!(over.models, [part(Some("gpt-5-codex"), 300, 10, 0)]);
        assert_eq!(over.usage, Some(Usage { fresh: 300, out: 10, cached: 0, ..Default::default() }));
        // A session of no turns that said a model is all other, and one with no totals has none.
        assert_eq!(digest_text(Product::Codex, &[codex_total(10, 2, 3)]).models, [part(None, 8, 3, 2)]);
        assert_eq!(digest_text(Product::Codex, &[codex_turn("gpt-5-codex")]), Digest::default());
    }

    #[test]
    fn an_omp_or_pi_session_is_told_by_the_model_of_each_message_when_it_says() {
        let lines = [
            omp_said(Some("claude-sonnet-4-5"), 100, 10, 500, 20),
            omp_said(Some("gpt-5.1-codex"), 200, 40, 700, 0),
            omp_said(Some("claude-sonnet-4-5"), 50, 5, 0, 0),
            omp_said(None, 7, 3, 0, 0),
        ];
        // The 20 tokens that the first message wrote to the cache are a write of five minutes, in its model's part and in the whole (b1446).
        let mut sonnet = part(Some("claude-sonnet-4-5"), 170, 15, 500);
        sonnet.usage.wrote_5m = 20;
        let want = [sonnet, part(Some("gpt-5.1-codex"), 200, 40, 700), part(None, 7, 3, 0)];
        for product in [Product::Omp, Product::Pi] {
            let digest = digest_text(product, &lines);
            assert_eq!(digest.models, want, "{product:?}");
            assert_eq!(digest.usage, Some(Usage { fresh: 377, out: 58, cached: 1200, wrote_5m: 20, ..Default::default() }), "{product:?}");
        }
    }

    #[test]
    fn what_the_models_used_is_counted_for_seven_days_and_for_thirty() {
        let day = 86_400;
        let now = UNIX_EPOCH + Duration::from_secs(20_000 * day + 12 * 3600);
        let used = |root: &str, days_ago: u64, usage: (u64, u64, u64), models: Vec<ByModel>| Used {
            product: Product::Claude,
            root: root.into(),
            at: now - Duration::from_secs(days_ago * day + 60),
            usage: Usage { fresh: usage.0, out: usage.1, cached: usage.2, ..Default::default() },
            models,
            cost_nanos: 0,
        };
        let rows = [
            used("/w/app", 2, (1000, 100, 50), vec![part(Some("sonnet"), 800, 80, 50), part(Some("opus"), 200, 20, 0)]),
            used("/w/app", 10, (500, 50, 0), vec![part(Some("sonnet"), 500, 50, 0)]),
            // What an older Cursio at the other end told: no models, so all of it is other.
            used("/w/site", 20, (300, 30, 5), Vec::new()),
            // A session whose models do not add up to what it used: the rest of it is other, and is never lost.
            used("/w/app", 1, (100, 10, 0), vec![part(Some("haiku"), 60, 6, 0)]),
            // Too old for either.
            used("/w/app", 40, (9_999, 9_999, 9_999), vec![part(Some("sonnet"), 9_999, 9_999, 9_999)]),
        ];
        let week = spend(&rows, now, 0, 7);
        assert_eq!(week.sessions, 2);
        assert_eq!(
            week.models,
            [part(Some("sonnet"), 800, 80, 50), part(Some("opus"), 200, 20, 0), part(Some("haiku"), 60, 6, 0), part(None, 40, 4, 0)]
        );
        let month = spend(&rows, now, 0, 30);
        assert_eq!((month.sessions, month.days.len()), (4, 30));
        // The one that used most first; where two used as much, the one that has a name first.
        assert_eq!(
            month.models,
            [part(Some("sonnet"), 1300, 130, 50), part(None, 340, 34, 5), part(Some("opus"), 200, 20, 0), part(Some("haiku"), 60, 6, 0)]
        );
        // Whatever the days are, the models add up to what the days do.
        for spent in [&week, &month] {
            let by_model = spent.models.iter().fold(Usage::default(), |mut sum, part| {
                sum.add(part.usage);
                sum
            });
            assert_eq!(by_model.total(), spent.all().total());
            assert_eq!(by_model.cached, spent.all().claude.cached);
        }
        // The seven days are the first seven of the thirty.
        assert_eq!(&month.days[..7], &week.days[..]);
        assert_eq!(month.days[10].total(), 550);
        assert_eq!(month.days[20].total(), 330);
        // Models that used the same are told by name, and what no model was said for comes last; a month of nothing has none.
        let tie = [used("/w/app", 0, (9, 0, 0), vec![part(Some("b"), 3, 0, 0), part(None, 3, 0, 0), part(Some("a"), 3, 0, 0)])];
        assert_eq!(spend(&tie, now, 0, 7).models, [part(Some("a"), 3, 0, 0), part(Some("b"), 3, 0, 0), part(None, 3, 0, 0)]);
        assert!(spend(&[], now, 0, 30).models.is_empty());
    }

    #[test]
    fn the_models_of_a_session_go_over_the_wire_and_an_older_cursio_says_none() {
        let now = UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
        let told = UsedTold {
            root: "/w/app".into(),
            product: Product::Claude,
            id: "x".into(),
            secs_ago: 5,
            usage: Some(Usage { fresh: 8, out: 4, cached: 6, ..Default::default() }),
            models: vec![part(Some("claude-opus-4-6"), 5, 3, 6), part(None, 3, 1, 0)],
            recap: None,
            cost_nanos: 0,
        };
        let line = serde_json::to_string(&told).unwrap();
        assert_eq!(serde_json::from_str::<UsedTold>(&line).unwrap(), told);
        // What it says of no model has no name in it, and what a session of none has no list.
        assert!(line.contains(r#"{"usage":{"fresh":3,"out":1,"cached":0}}"#), "{line}");
        let used = told.used(now).unwrap();
        assert_eq!(used.models, told.models);
        assert_eq!(told.digest().models, told.models);
        let bare = UsedTold { models: Vec::new(), ..told.clone() };
        assert!(!serde_json::to_string(&bare).unwrap().contains("models"));
        // A row from a Cursio that does not tell the models reads as one that has none.
        let old: UsedTold = serde_json::from_str(r#"{"root":"/w/app","product":"claude","id":"x","secs_ago":5,"usage":{"fresh":1,"out":2,"cached":3}}"#).unwrap();
        assert!(old.models.is_empty());
        assert!(old.used(now).unwrap().models.is_empty());
    }

    #[test]
    fn a_month_of_sessions_is_read_once_and_stays_known_so_that_thirty_days_cost_what_seven_do_again() {
        let dir = folder("digest-month");
        let now = SystemTime::now();
        let mut paths = Vec::new();
        for ix in 0..300 {
            let path = dir.join(format!("{ix}_o.jsonl"));
            write(&path, &[&omp_said(Some("claude-sonnet-4-5"), 10, 1, 0, 0)], 3600 + ix as u64, now);
            let past = Past { product: Product::Omp, id: format!("o{ix}"), title: "t".into(), cwd: "/w/app".into(), at: now, file: Some(path.clone()), archived: false, named: false };
            assert_eq!(digest(&past).unwrap().models, [part(Some("claude-sonnet-4-5"), 10, 1, 0)]);
            paths.push(path);
        }
        // None of them was let go of to make room for the others: a second look does not read a file.
        let known = digests().lock().unwrap();
        let missing: Vec<&PathBuf> = paths.iter().filter(|path| !known.contains_key(*path)).collect();
        assert!(missing.is_empty(), "{} of 300 are not known any more", missing.len());
        drop(known);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_account_profile_does_not_hide_default_home_sessions() {
        let root = std::env::temp_dir().join(format!("cursio-homes-acct-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        let accounts = root.join("accounts");
        std::fs::create_dir_all(home.join(".claude").join("projects")).unwrap();
        std::fs::create_dir_all(home.join(".omp").join("agent").join("sessions")).unwrap();

        let now = 1_760_000_000;
        let claude_prof = crate::accounts::add_in(&accounts, Product::Claude, "work", now).unwrap();
        let omp_prof = crate::accounts::add_in(&accounts, Product::Omp, "work", now).unwrap();

        // While the profile directories are empty, Homes::here_in keeps the default home directories.
        let resolved = Homes::here_in(&home, &accounts, |_| None, now);
        assert_eq!(resolved.claude, home.join(".claude"));
        assert_eq!(resolved.omp, home.join(".omp/agent"));

        // Once the profile directories contain session subdirectories with files, Homes::here_in uses them.
        let proj = claude_prof.dir.join("projects").join("-tmp");
        std::fs::create_dir_all(&proj).unwrap();
        std::fs::write(proj.join("s1.jsonl"), "{}\n").unwrap();
        let omp_sess = omp_prof.dir.join("sessions").join("--tmp--");
        std::fs::create_dir_all(&omp_sess).unwrap();
        std::fs::write(omp_sess.join("2026_1.jsonl"), "{}\n").unwrap();

        let populated = Homes::here_in(&home, &accounts, |_| None, now);
        assert_eq!(populated.claude, claude_prof.dir);
        assert_eq!(populated.omp, omp_prof.dir);

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn resume_args_and_acp_args_preserve_all_native_flags_and_round_trip_between_chat_and_tui() {
        let flags = ["--dangerously-skip-permissions", "--plugin-dir", "/Users/me/.claude/plugins/custom", "--model", "claude-sonnet-4-5"];

        // Chat UI -> Native TUI handoff with active ACP session ID
        let acp_argv = Product::Claude.acp_args(Some("ses_abc_123"), &flags).unwrap();
        assert_eq!(
            acp_argv,
            [
                "acp",
                "--name",
                "Claude Code",
                "--resume",
                "ses_abc_123",
                "--",
                "npx",
                "-y",
                // Mended to the new fact of fix153 t1: the line of Claude Code's adapter names the version that was tried.
                "@agentclientprotocol/claude-agent-acp@0.115.1",
                "--dangerously-skip-permissions",
                "--plugin-dir",
                "/Users/me/.claude/plugins/custom",
                "--model",
                "claude-sonnet-4-5",
            ]
        );

        // Handoff from that ACP invocation to Native TUI preserves 100% of native flags/plugins without duplicating --resume.
        let tui_argv = Product::Claude.resume_args("ses_abc_123", &acp_argv).unwrap();
        assert_eq!(
            tui_argv,
            [
                "claude",
                "--resume",
                "ses_abc_123",
                "--dangerously-skip-permissions",
                "--plugin-dir",
                "/Users/me/.claude/plugins/custom",
                "--model",
                "claude-sonnet-4-5",
            ]
        );

        // Handoff back from Native TUI -> Chat UI (`session/load` via `--resume`) produces the exact same ACP argv.
        let round_trip_acp = Product::Claude.acp_args(Some("ses_abc_123"), &tui_argv).unwrap();
        assert_eq!(round_trip_acp, acp_argv);

        // Verify all other products round-trip their native flags cleanly too.
        for (product, id, extra) in [
            (Product::Codex, "th_99", &["-m", "o3", "--full-auto"][..]),
            (Product::Omp, "omp_7", &["--thinking", "high", "--extension", "foo"][..]),
            (Product::Pi, "pi_3", &["--provider", "anthropic"][..]),
            (Product::Cursor, "cur_5", &["--model", "sonnet"][..]),
            (Product::OpenCode, "ses_8", &["--model", "anthropic/claude"][..]),
        ] {
            let tui = product.resume_args(id, extra).unwrap();
            let acp = product.acp_args(Some(id), &tui).unwrap();
            let tui_again = product.resume_args(id, &acp).unwrap();
            assert_eq!(tui_again, tui, "{product:?}");
            for flag in extra {
                assert!(tui.iter().any(|w| w == flag), "{product:?} missing {flag} in {tui:?}");
                assert!(acp.iter().any(|w| w == flag), "{product:?} missing {flag} in {acp:?}");
            }
        }

        // Unsafe session IDs are rejected in both resume_args and acp_args.
        assert!(Product::Claude.resume_args("--bad", &flags).is_none());
        assert!(Product::Claude.acp_args(Some("bad;rm"), &flags).is_none());

        // Codex uses `-s` for `--sandbox` (not `--session`): preserve `-s workspace-write` and do not mistake it for a session ID.
        let codex_argv = vec!["codex".to_string(), "-s".to_string(), "workspace-write".to_string(), "-m".to_string(), "o3".to_string()];
        assert_eq!(
            Product::Codex.preserve_native_args(&codex_argv),
            vec!["-s".to_string(), "workspace-write".to_string(), "-m".to_string(), "o3".to_string()]
        );
    }

    #[test]
    fn omps_native_protocol_word_is_the_adapters_and_never_goes_into_its_screen() {
        // A Thread runs `omp --mode rpc`; the same tab in its Terminal form has to start omp's own screen, and a Thread
        // started from a screen's flags has the word once.
        let thread = ["omp", "--mode", "rpc", "--thinking", "high"];
        assert_eq!(Product::Omp.resume_args("omp_7", &thread).unwrap(), ["omp", "--resume", "omp_7", "--thinking", "high"]);
        assert_eq!(Product::Omp.resume_with_args("omp_7", &["--mode=rpc", "--thinking", "high"]).unwrap(), "omp --resume omp_7 --thinking high");
        let chat = Product::Omp.chat_with_args(Some("omp_7"), &thread).unwrap();
        assert!(chat.ends_with("-- omp --mode rpc --thinking high"), "{chat}");
        // Another agent's `--mode` is its own flag, and omp's other modes are not the adapter's.
        assert_eq!(Product::Claude.preserve_native_args(&["claude", "--mode", "rpc"]), ["--mode", "rpc"]);
        assert_eq!(Product::Omp.preserve_native_args(&["omp", "--mode", "json"]), ["--mode", "json"]);
    }

    #[test]
    fn earlier_includes_live_and_archived_copies_of_a_project() {
        // The folders of a copy are told as the disk spells them (what an agent's own cwd is), and a temp folder on a Mac is under a link.
        let dir = crate::os_fs::canonical(folder("copies")).unwrap();
        let now = SystemTime::now();
        let homes = homes_in(&dir);
        let repo = dir.join("app");
        let live_copy = dir.join("worktrees/app/feat-a");
        std::fs::create_dir_all(repo.join(".git/worktrees/feat-a")).unwrap();
        std::fs::create_dir_all(&live_copy).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(live_copy.join(".git"), format!("gitdir: {}\n", repo.join(".git/worktrees/feat-a").display())).unwrap();
        std::fs::write(repo.join(".git/worktrees/feat-a/gitdir"), format!("{}\n", live_copy.join(".git").display())).unwrap();
        std::fs::write(repo.join(".git/worktrees/feat-a/commondir"), "../..\n").unwrap();
        std::fs::write(repo.join(".git/worktrees/feat-a/HEAD"), "ref: refs/heads/feat-a\n").unwrap();

        let archived_copy = dir.join("app-worktrees/old-task");
        // (A path is written into a JSON string as JSON writes one: a backslash of Windows twice.)
        let main_line = format!(r#"{{"type":"user","cwd":"{}","message":{{"content":"in main"}}}}"#, crate::testkit::in_json(&repo));
        let live_line = format!(r#"{{"type":"user","cwd":"{}","message":{{"content":"in live copy"}}}}"#, crate::testkit::in_json(&live_copy));
        let arch_line = format!(r#"{{"type":"user","cwd":"{}","message":{{"content":"in archived copy"}}}}"#, crate::testkit::in_json(&archived_copy));

        write(
            &homes.claude.join("projects").join(claude_folder(&repo)).join("c-main.jsonl"),
            &[&main_line],
            3000,
            now,
        );
        write(
            &homes.claude.join("projects").join(claude_folder(&live_copy)).join("c-live.jsonl"),
            &[&live_line],
            2000,
            now,
        );
        write(
            &homes.claude.join("projects").join(claude_folder(&archived_copy)).join("c-arch.jsonl"),
            &[&arch_line],
            1000,
            now,
        );

        let found = earlier(&repo, &homes, 20, now);
        let ids: Vec<&str> = found.iter().map(|past| past.id.as_str()).collect();
        assert_eq!(ids, ["c-arch", "c-live", "c-main"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn omp_and_pi_session_files_with_recorded_cost_totals_use_the_dollar_sum_in_kinds_cost_and_fall_back_when_zero_or_absent() {
        use crate::config::Price;
        let dir = folder("omp-pi-cost");
        let now = UNIX_EPOCH + Duration::from_secs(20_000 * 86_400 + 12 * 3600);
        let root_priced = PathBuf::from("/w/priced");
        let root_zero = PathBuf::from("/w/zero");
        let homes = homes_in(&dir);
        write(
            &homes.omp.join("sessions").join(omp_folder(&root_priced)).join("1_o1.jsonl"),
            &[
                r#"{"type":"session","id":"o1","cwd":"/w/priced"}"#,
                r#"{"type":"message","message":{"role":"user","content":[{"type":"text","text":"do it"}]}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"First."}],"usage":{"input":100,"output":10,"cacheRead":0,"cacheWrite":0,"cost":{"total":0.125}}}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Second."}],"usage":{"input":200,"output":20,"cacheRead":0,"cacheWrite":0,"cost":{"total":0.075}}}}"#,
            ],
            3600,
            now,
        );
        write(
            &homes.pi.join("sessions").join(omp_folder(&root_priced)).join("1_p1.jsonl"),
            &[
                &pi_header("p1", "/w/priced"),
                &pi_asked("do it"),
                r#"{"type":"message","id":"a","message":{"role":"assistant","content":[{"type":"text","text":"Pi done."}],"usage":{"input":400,"output":40,"cacheRead":0,"cacheWrite":0,"cost":{"total":0.30}}}}"#,
            ],
            3600,
            now,
        );
        write(
            &homes.omp.join("sessions").join(omp_folder(&root_zero)).join("1_o2.jsonl"),
            &[
                r#"{"type":"session","id":"o2","cwd":"/w/zero"}"#,
                r#"{"type":"message","message":{"role":"user","content":[{"type":"text","text":"do it"}]}}"#,
                r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Zero."}],"usage":{"input":1000000,"output":0,"cacheRead":0,"cacheWrite":0,"cost":{"total":0.0}}}}"#,
            ],
            3600,
            now,
        );

        let fallback = Price { fresh: 2.5, out: 10.0, cached: 0.25 };
        let priced_rows: Vec<Used> = used_in(&homes, std::slice::from_ref(&root_priced), 10, None, now)
            .iter()
            .filter_map(|row| row.used(now))
            .collect();
        let priced_spend = spend(&priced_rows, now, 0, 7);
        let both_cost = priced_spend.today().cost([None, None, None]).expect("recorded cost should not require prices[2]");
        assert!((both_cost - 0.50).abs() < 1e-6, "expected 0.50 ($0.20 omp + $0.30 pi), got {both_cost}");
        let all_cost = priced_spend.all().cost([None, None, Some(fallback)]).expect("recorded cost should win over prices[2]");
        assert!((all_cost - 0.50).abs() < 1e-6, "expected 0.50, got {all_cost}");

        let zero_rows: Vec<Used> = used_in(&homes, std::slice::from_ref(&root_zero), 10, None, now)
            .iter()
            .filter_map(|row| row.used(now))
            .collect();
        let zero_spend = spend(&zero_rows, now, 0, 7);
        assert_eq!(zero_spend.today().cost([None, None, None]), None);
        let fallback_cost = zero_spend.today().cost([None, None, Some(fallback)]).expect("zero recorded cost should fall back to prices[2]");
        assert!((fallback_cost - 2.5).abs() < 1e-6, "expected 2.5, got {fallback_cost}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

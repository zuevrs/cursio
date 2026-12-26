//! The Agent Client Protocol (version 1), from the side of the one who uses
//! the agent: `cursio acp -- gemini --experimental-acp` runs an agent that
//! speaks it, and is the conversation with it on the screen of a pane.
//!
//! Any agent that speaks the protocol is then a program in a pane like
//! another: it has its tab, it is on the rail, it is driven from the command
//! line, it keeps running when the window is closed, it may be on another
//! computer.
//!
//! Everything that decides anything is in `Engine`, which is given what
//! happens (a line from the agent, a key, the time) and says what to do about
//! it (write this, send that, tell the pane this): it has no terminal, no
//! process and no clock, and is tested without them. `run` is the little that
//! connects it to the world.

mod air;
mod ask;
mod auth;
mod child;
// The program that starts an agent for a Thread (`agent_command`, `agent_env`). `own_program_env` is also read by the update of an agent, which tells what the next Thread will run.
pub(crate) mod cli;
// What a close of a Thread with a turn at work says to an agent whose own Stop is what ends its commands (Hermes Agent), before the agent is ended.
mod close_cancel;
// What an agent says its context is made of when it is asked (`/context`): the words of the answers that are read (Claude Code's, omp's), read into a snapshot of `chat::parts`, never guessed.
mod context_parts;
// How busy the computer is that an agent starts on, and the longer wait for `initialize` that a busy one is given.
pub(crate) mod computer_load;
mod dialect;
// Whether a kind of call is one that nothing of the Thread has a word for: the Thread gives such a call, where it was given words, the row of a tool of a server. The function has no gate; only the
// window reads it through here, so a build with no window leaves the line unused.
#[allow(unused_imports)]
pub(crate) use dialect::is_unheard_kind;
mod direct;
pub(crate) mod dsh_history;
// dsh over its own SDK (`dsh --profile sdk`): the second bridge for the agent, beside the one that ACP gives it, chosen by the card.
pub(crate) mod dsh_sdk;
mod engine;
pub(crate) mod git_roots;
#[cfg(test)]
mod fuzz;
mod list;
// When a request of an agent to change its mode is answered for the person (the switch `Plan without asking`): the one rule, which the engine of a window and of a session server both ask.
mod mode_switch;
// What an agent's answer to `initialize` says, read once into a `Said` that a window is told (`vendors::session_actions`).
mod negotiated;
// A session copied for a fork of omp (`session/fork` by a session id).
pub(crate) mod omp_copy;
mod omp_facts;
// The `form` that omp 19.1.0 asks its `ask` tool by: the HTML read, the card that it is asked by, and the answer that is checked before it is sent.
pub(crate) mod omp_form;
// What a helper of omp says in its card: its words, as rows of the card (the calls of it are told by `omp_rpc`).
mod omp_helper;
// What omp says when the Bun that runs it is older than the one it needs (the minimum, the one found, `bun upgrade`), and how a Thread reads it.
mod omp_bun;
// What omp 19 says when it opens or writes another file than the one it was given (a continuation of the session), and how a Thread reads it: no word of it is a person's.
mod omp_redirect;
// What a start line of omp's own protocol is, in either of its two modes (`--mode rpc`, `--mode rpc-ui`): the one place that reads those words.
pub(crate) mod omp_mode;
pub mod omp_rpc;
// The commands that omp runs in the background, as its own `/jobs` lists them: read for rows of the tray, and the prompt that stops one (`omp_rpc::jobs`, `engine::omp_jobs`).
mod omp_jobs;
// pi's own protocol (`pi --mode rpc`), the road of a Thread of pi unless a word picks the adapter: the bridge between the engine and the program (`vendors::pi::Route`).
pub mod pi_rpc;
// The accounts that omp has a login for, as the window of `/logout` asks for them: the reading that waits for the answers of the bridge, and the updates it tells (b2394).
mod omp_logout;
mod omp_tree;
mod options;
// The places that the turns of the Threads of a computer take, so that no more than the person's limit of them work at once (`engine/room.rs`). `held_here` counts them for the Computer that
// is asked whether new work fits (`dispatch::real::fit_here`).
pub(crate) mod places;
pub mod plan;
mod preview;
mod stages;
// The paragraph that tells an agent where it runs, as the system prompt of its session, and what an agent says that decides whether it is given one.
mod system_paragraph;
// Whether a Thread of Claude Code asks for summaries of its thoughts (the switch `Thinking summaries`), and the option that says so in the request that begins a session.
mod thinking_summaries;
#[cfg(test)]
pub(crate) mod tests;
mod tools;
#[cfg(test)]
mod trace_tests;
mod traffic;
mod transcript;
pub(crate) mod warm;
mod wire;
mod write;
mod unknown_tool;
// A command-line parser's words for a flag or a word of the line that it does not know: the engine starts a program again without a flag that an older one lacks, and the window says that a program is too old.
mod usage_words;
#[cfg(any(test, feature = "offscreen"))]
pub(crate) mod strict;
// The models of an agent read over a connection of its own, with no Thread (`models_probe`, build322): what the first menu's tab of another agent lists.
mod models_read;
// One thing asked of an agent about one session it keeps, by the agent's own method (`session/delete`, `session/set_title`): the Sessions row's `Delete…` and its rename.
#[cfg(feature = "gui")]
mod keeping;
// What a helper of Claude Code said, read back from the file that Claude Code keeps of it, for the chip `Transcript` of its card (`engine::helper_record`).
mod claude_helper;
// Signing out of an agent that says it can (ACP `logout`) over a connection of its own, with no Thread: `Sign out` on the Accounts page.
mod sign_out;
// The real wires of 2026-12-06 (helpers, loop wakeups, questions, Stop, attachments), replayed with a person at the window.
#[cfg(test)]
mod trace_cells_tests;

use std::collections::{HashMap, VecDeque};
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::chat::{self, AskKind};
use crate::elicit::{self, Kind};
use crate::hooks::Told;
use crate::ttyio::{self, Choice, Decoder, Edit, Key, Line, Picked};
use crate::wire::AgentState;

pub use self::child::{Stage, stage_of};
pub use self::cli::command;
pub(crate) use self::cli::exit_words;
pub(crate) use self::cli::is_system_status;
pub(crate) use self::cli::program_text;
// The band of a Thread reads the code back from the note that the engine made of it.
#[allow(unused_imports)]
pub(crate) use self::cli::exit_code_of;
// The server's tests ask whether a saved session would draw a report of a helper as a message of the person (`server::wake_words_tests`).
#[cfg(test)]
pub(crate) use self::transcript::is_subagent_wake_prompt;
#[cfg(all(test, feature = "gui"))]
pub(crate) use self::cli::spawn_failure_events;
// The events of a start that ends because the adapter of its agent could not be put on the computer: the window's tests are told what the program would tell (`chat_states::adapter_words_tests`).
#[cfg(test)]
pub(crate) use self::direct::stopped_events;
pub use self::dialect::subagent_args_of;
// The one table of the internal addresses that omp's dialect knows: what a Thread reads as the speech of a device (`chat::quiet`).
pub(crate) use self::dialect::is_omp_uri;
// The one test of whether a text is the note of the person's standing instructions that goes before their words (`system_paragraph::first_turn_note`), which no replay and no title takes for what the person said.
pub(crate) use self::system_paragraph::{after_the_note, begins_with_the_note, begins_with_the_standing_note};
// What the Thread of an assistant says of who it is, and of what the person decided for it, with the person's first words (`system_paragraph::standing_note_with`), asked by the window that knows whose
// Thread it is (the session server has no window).
#[allow(unused_imports)]
pub(crate) use self::system_paragraph::{standing_note_for, standing_note_with};
// The note as it is put before the person's words, for the tests of the previews of the agents' own records (`vendors::preview_note_tests`): they are held to what the note IS, so that a change of its words changes what is left out with them.
#[cfg(test)]
pub(crate) use self::system_paragraph::first_turn_note_with;
pub(crate) use self::engine::{FETCHING_START_WITHIN, folders_here, launcher_silent_words, lines_seen};
// What an agent's commands run in, read and ended with a Thread by the server too (`close_pane`, `shutdown`), which does not know the engine.
pub(crate) use self::engine::command_groups;
// What the agent of a Thread last said its access was, which the window that gives a Thread that goes on from another no more than that asks for (`workspace::fork_carry`); the session server, which has no window, does not.
#[allow(unused_imports)]
pub(crate) use self::engine::kept_access;
// What that agent said is kept for the session under the folder that a Thread goes on in, before the program that goes on there is begun (`workspace::thread_attach`); the session server, which has no window, does not.
#[allow(unused_imports)]
pub(crate) use self::engine::carry_access;
// What a failed load says when another program has the session open, which the words of a Thread's failure read too (`thread_states::is_in_use`); the session server, which has no window, does not.
#[allow(unused_imports)]
pub(crate) use self::engine::HELD_SESSION_PHRASES;

/// An adapter without a way back has not said the conversation is gone.
pub(crate) const ASSISTANT_RESUME_UNAVAILABLE: &str = "This agent cannot resume the assistant’s Thread";
// What a parser says of a word that it does not know, read by the window's account of a start that ended (`thread_states::ended`); the session server, which has no window, does not.
#[allow(unused_imports)]
pub(crate) use self::usage_words::names_an_unknown_word;
#[cfg(test)]
pub(crate) use self::engine::{Engine, Ev, learned_settings};
pub use self::list::{Listed, NO_LIST, list_within, seconds_of, usable_id};
pub(crate) use self::options::{Approve, ForkPoint, walk_options};
#[cfg(test)]
pub(crate) use self::options::{Options, folder_line, parse_args};
#[cfg(test)]
pub(crate) use self::wire::parse;
#[cfg(all(test, feature = "gui"))]
pub(crate) use self::wire::usage_of;
// The address of a file as the window and a script write it (`links`, `quicklook`, `guide`, `elicit`). What is attached to a message goes by `wire::escaped_file_uri`, which the engine has through `use self::wire::*`, so the session server,
// which has no window, does not read this name.
#[allow(unused_imports)]
pub(crate) use self::wire::file_uri;
pub use self::transcript::{Detail, Step, StepStatus};
#[allow(unused_imports)]
pub use self::write::{ModelUsed, write_within_as};
#[allow(unused_imports)]
pub use self::models_read::{Heard, read_models_from_initialize_within, read_models_heard_within};
#[allow(unused_imports)]
pub use self::sign_out::{SignedOut, sign_out_within};
#[cfg(feature = "gui")]
pub use self::keeping::{Chore, Kept, WITHIN as KEEPING_WITHIN, keep_within};
pub(crate) use self::tools::{scope_gives_tools, scope_reads_threads};
#[cfg(feature = "gui")]
pub(crate) use self::tools::restored_scope;
#[cfg(feature = "gui")]
pub(crate) use self::auth::who_of_sign_in_question;

use self::ask::*;
use self::auth::*;
use self::engine::*;
use self::options::*;
use self::tools::*;
use self::transcript::*;
use self::wire::*;

/// The version of the protocol this speaks.
pub const PROTOCOL: u64 = 1;

#[cfg(test)]
mod dialect_hostile_tests;

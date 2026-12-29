//! Carrying on the agents of the last session after a restart (`resume_agents`).
//!
//! When the session server has kept running across a window close (`state.server_id == session.server_id()`), `Workspace::restore`
//! reattaches to the live panes and nothing here is needed. When the machine or the session server was restarted (`server_id`
//! changed), each pane that was running an agent before the restart (`TabState.agents`) is resumed in the form it was in:
//! - Screen agents (`chat == false`) run `Product::resume(session)` (preserving any extra flags from `SavedAgent.command`) when a
//!   session id was reported;
//! - Chat agents (`chat == true`) run `cursio acp --name <agent> --resume <session> -- <adapter>` (`session/load`);
//! - Agents that never reported a session id (`GuessOnly`, e.g. `omp` or `pi` without a hook session), or whose binary is not on
//!   `PATH` (`MissingCommand`), or whose session file is gone (`MissingSession`), are not started — never a crash loop and never a
//!   blank new agent session. A screen is left a plain shell with one quiet selectable line saying why; a Thread is left as the Thread
//!   of an agent that could not be opened is, with its card and the ways out of it (`Terminal::fail_to_open`, `chat_states::ended`).
//!   The exceptions are Threads that nothing was lost in: one that went on with another agent and was not spoken to since (`Fresh`,
//!   `fix179` t1: its session does not exist yet because it is written at the first message, but the window kept the rows above it and
//!   the pointer to the brief that the first message carries (`chat_kept`), so it opens as a Thread with those and begins its session
//!   at that message), and one that nobody ever spoke in (`Blank`, `SavedAgent::spoken`), which begins anew with no note.
//!
//! Agent launches are staggered: the active tab's panes start first, followed by remaining tabs `RESUME_STAGGER` (700 ms) apart,
//! capped by CPU core count (`std::thread::available_parallelism`), showing `"Resuming"` in the tab and rail activity states until
//! the first hook or `Hello` arrives.
//!
//! The window of a Computer (`Workspace::machine`) does the same once the Computer has said which programs it has (`carry_on_there`,
//! `resume_there`): its agents are judged by what the Computer has and never by this Mac, only an agent that goes back to a session is
//! started (never one begun anew), and an agent that is up on the Computer already is never started a second time.

use super::*;
use crate::config::SavedAgent;
use crate::sessions::Product;
use crate::vendors::restart_words::{self, Resumed, Rule};
use std::collections::BTreeMap;
use std::time::{SystemTime, UNIX_EPOCH};

impl Workspace {
    pub(super) fn restore_thread_tools(&self, action: &mut WhatToDo, saved: &SavedAgent, cwd: Option<&Path>) {
        if !saved.chat { return }
        let (command, label) = match action {
            WhatToDo::Chat { command, label, .. } | WhatToDo::Blank { command, label } | WhatToDo::Fresh { command, label, .. } => (command, label),
            _ => return,
        };
        let started = saved.command.as_deref();
        if let Some(line) = started {
            let limit = self.tools_for_line(cwd, command);
            crate::agents::cap_restored_tools(line, command, limit);
        }
        // A cold start also goes through line_for_new_pane. Only subtract
        // here: never choose an owner from a session id or undo a denial by
        // filtering out a second, archived claim.
        if self.machine.is_some() { return }
        let Some(session) = saved.session.as_deref() else { return };
        let people = self.assistants.store.read();
        let restrict = !crate::assistants::opening::readable(&people) || people.all().iter().any(|one| {
            one.bindings.iter().any(|tie| tie.conversation.as_deref() == Some(session))
                && (started.and_then(crate::agents::saved_tools_scope).is_none()
                    || !super::assistant_toolbox::access::blocked(one.id.as_str()).is_ok_and(|policy| !policy.blocks_launch_tools()))
        });
        if restrict && !lock_restored_tools(command) {
            *action = WhatToDo::GuessOnly {
                label: label.clone(),
                note: tr!("Tool restrictions could not be applied. Reopen this Thread from the assistant.").to_string(),
            };
        }
    }
}

fn lock_restored_tools(line: &mut String) -> bool {
    let Some((_, scope)) = crate::agents::verified_chat_options(line) else { return false };
    if scope == Some("none") { return true }
    let Some(capped) = super::assistant_toolbox::access::without_tools(line.clone()) else { return false };
    if crate::agents::saved_tools_scope(&capped) != Some("none") { return false }
    *line = capped;
    true
}

/// Delay between staggered agent launches after a restart.
pub(crate) const RESUME_STAGGER: Duration = Duration::from_millis(700);

/// How long after the link to a Computer is up again its panes are looked at for the ones that went with a server that was replaced (`carry_on_lost`): each pane hears that it
/// is gone from a queue of its own as the link comes up (`Session::resume`), a moment after the window hears of the link, and the Computer lists the panes it has now in that time.
pub(crate) const LOST_SETTLE: Duration = Duration::from_millis(400);

/// What `carry_on` decides to do for a `SavedAgent` when restoring a pane after a server restart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WhatToDo {
    /// Resume the agent in its own terminal screen (`claude --resume <id>`, `codex resume <id>`, etc.).
    Screen {
        command: String,
        session: String,
        label: String,
    },
    /// Resume the agent as a chat (`"$CURSIO_BIN" acp --name ... --resume <id> -- ...`).
    Chat {
        command: String,
        session: String,
        label: String,
    },
    /// A Thread that went on with another agent and has not been spoken to since (`workspace::quiet_switch`): the agent writes its session's
    /// file at the first message, so there is none to go back to, and `decide` called it gone (`MissingSession`). The window kept the rows above
    /// the session and the pointer that the first message carries (`chat_kept`, filed under `session`), so the Thread opens as a Thread with
    /// `command`, which begins a session of its own (no `--resume`), and gets those rows back from `session`.
    Fresh {
        command: String,
        session: String,
        label: String,
    },
    /// A Thread that nothing was ever said in (`SavedAgent::spoken` is false), whose session is not on disk or was never reported: most agents write a session's
    /// file at the first message, so there is none to go back to and nothing was lost. The Thread begins anew with `command` (no `--resume`), in the same place, and
    /// no note says that a session is gone: none was.
    Blank {
        command: String,
        label: String,
    },
    /// The agent was running before the restart, but no session id was reported (e.g. `omp` or `pi` without a session hook).
    /// Leave the pane a plain shell with a quiet selectable line offering Sessions in the search (`⌘⇧S`) or in the Sessions panel.
    GuessOnly {
        label: String,
        note: String,
    },
    /// The agent's binary (`Product::binary()`) is not installed on `PATH`. Leave the pane a plain shell with a quiet selectable
    /// line explaining why.
    MissingCommand {
        label: String,
        binary: String,
        note: String,
    },
    /// The session that the agent was in is gone. Leave the pane a plain shell with a quiet selectable line explaining why.
    MissingSession {
        label: String,
        session: String,
        note: String,
    },
}

/// Decides how to restore `saved` given predicates for whether an executable binary is installed and whether a `Product`'s
/// session still exists, under the rule that an agent has until the person says another (`Rule::Safe`).
#[cfg(test)]
pub(crate) fn decide(
    saved: &SavedAgent,
    binary_installed: impl Fn(&str) -> bool,
    session_exists: impl Fn(Product, &str) -> bool,
) -> WhatToDo {
    decide_under(saved, Rule::default(), binary_installed, session_exists)
}

/// `decide` under the rule that the person chose for the agent (`Rule`): the flags of the line that comes back are the ones that rule lets through, and never more than the line had.
pub(crate) fn decide_under(
    saved: &SavedAgent,
    rule: Rule,
    binary_installed: impl Fn(&str) -> bool,
    session_exists: impl Fn(Product, &str) -> bool,
) -> WhatToDo {
    let product = saved.product.or_else(|| Product::named(&saved.agent));
    let label = product
        .map(|p| p.name().to_string())
        .or_else(|| tabs::non_empty(Some(saved.agent.as_str())).map(str::to_string))
        .unwrap_or_else(|| tr!("Agent").to_string());

    let custom_acp = saved
        .command
        .as_deref()
        .filter(|_| saved.chat)
        .and_then(custom_acp_after_dash_dash);

    // Check whether the required binary is installed.
    if let Some((bin, after_dash)) = custom_acp {
        if !binary_installed(bin) && !first_command_path_exists(after_dash) {
            return WhatToDo::MissingCommand {
                note: missing_command_note(&label, bin),
                label,
                binary: bin.to_string(),
            };
        }
    } else if let Some(product) = product {
        let bin = product.binary();
        if !binary_installed(bin) {
            return WhatToDo::MissingCommand {
                note: missing_command_note(&label, bin),
                label,
                binary: bin.to_string(),
            };
        }
    } else {
        let bin = saved
            .command
            .as_deref()
            .and_then(first_command_binary)
            .unwrap_or(saved.agent.as_str());
        if !binary_installed(bin) {
            return WhatToDo::MissingCommand {
                note: missing_command_note(&label, bin),
                label,
                binary: bin.to_string(),
            };
        }
    }

    // Without a valid reported session id, never start a blank new agent session: leave a quiet note in the shell.
    let Some(session) = saved
        .session
        .as_deref()
        .map(str::trim)
        .filter(|id| crate::sessions::valid_session_id(id))
    else {
        return WhatToDo::GuessOnly {
            note: guess_only_note(&label),
            label,
        };
    };

    // If the session is known to be gone, leave a quiet note in the shell instead of starting a failing command.
    if custom_acp.is_none()
        && let Some(product) = product
        && !session_exists(product, session)
    {
        return WhatToDo::MissingSession {
            note: missing_session_note(&label, session),
            label,
            session: session.to_string(),
        };
    }

    if saved.chat {
        // A Thread that nobody ever spoke in goes back with the word that says so (`--unspoken`): an agent that only resumes a session tells nothing of what was said in it, and the
        // wire cannot say that nothing was, so the Thread's own record does.
        let unspoken = |command: String| if saved.spoken { command } else { with_unspoken(&command) };
        if let Some((_, after_dash)) = custom_acp {
            let command = unspoken(format!("\"$CURSIO_BIN\" acp --name \"{label}\" --resume {session} -- {after_dash}"));
            return WhatToDo::Chat {
                command,
                session: session.to_string(),
                label,
            };
        }
        if let Some(product) = product {
            let carried = carried_words(saved, product, rule);
            if let Some(command) = product.chat_with_words(Some(session), &carried.words) {
                return WhatToDo::Chat {
                    command: unspoken(command),
                    session: session.to_string(),
                    label,
                };
            }
        }
        return WhatToDo::GuessOnly {
            note: guess_only_note(&label),
            label,
        };
    }

    // Screen mode (`chat == false`).
    if let Some(product) = product {
        let carried = carried_words(saved, product, rule);
        if let Some(command) = product.resume_with_words(session, carried.words) {
            return WhatToDo::Screen {
                command,
                session: session.to_string(),
                label,
            };
        }
    }

    WhatToDo::GuessOnly {
        note: guess_only_note(&label),
        label,
    }
}

/// `decide`, with the one exception to "never start a blank session" (`WhatToDo::Fresh`): a Thread whose session is not on disk, and whose pointer to the
/// brief still waits in the rows that the window kept (`pointer_waits(session)`), has said nothing to its agent yet. There is nothing in that session to
/// lose, the agent has none to go back to, and the rows and the pointer are all that the Thread is, so it begins a session of its own at the person's
/// first message. A Thread that was spoken to has no pointer waiting, and a session of it that is gone is gone: the note, as before.
#[cfg(test)]
pub(crate) fn decide_with_rows(
    saved: &SavedAgent,
    binary_installed: impl Fn(&str) -> bool,
    session_exists: impl Fn(Product, &str) -> bool,
    pointer_waits: impl Fn(&str) -> bool,
) -> WhatToDo {
    decide_with_rows_under(saved, Rule::default(), binary_installed, session_exists, pointer_waits)
}

/// `decide_with_rows` under the rule that the person chose for the agent (`decide_under`).
pub(crate) fn decide_with_rows_under(
    saved: &SavedAgent,
    rule: Rule,
    binary_installed: impl Fn(&str) -> bool,
    session_exists: impl Fn(Product, &str) -> bool,
    pointer_waits: impl Fn(&str) -> bool,
) -> WhatToDo {
    let action = decide_under(saved, rule, binary_installed, session_exists);
    // A Thread that nobody spoke in has no session to lose, whether the id it holds is not on disk or it never held one: it begins anew (`WhatToDo::Blank`). Only where the
    // agent's own line for it is known, and never where the session IS there: that one is gone back to, as it always was.
    let begins_anew = |label: &str| if saved.chat && !saved.spoken { begin_anew_line(saved, rule, label) } else { None };
    let (label, session, note) = match action {
        WhatToDo::MissingSession { label, session, note } => (label, session, note),
        WhatToDo::GuessOnly { label, note } => {
            return match begins_anew(&label) {
                Some(command) => WhatToDo::Blank { command, label },
                None => WhatToDo::GuessOnly { label, note },
            };
        }
        other => return other,
    };
    let product = saved.product.or_else(|| Product::named(&saved.agent));
    let command = product.filter(|_| saved.chat && pointer_waits(&session)).and_then(|product| product.chat_with_words(None, &carried_words(saved, product, rule).words));
    match command {
        Some(command) => WhatToDo::Fresh { command, session, label },
        // The pointer of a Thread that went on with another agent waits in its kept rows and is the one thing to carry (`Fresh`, above); with none, a session that was never
        // filed is no loss.
        None => match begins_anew(&label) {
            Some(command) => WhatToDo::Blank { command, label },
            None => WhatToDo::MissingSession { label, session, note },
        },
    }
}

/// The line that goes back to a session (`cursio acp ... --resume ID -- AGENT ...`) with the word that says nothing was ever said in it, put before the `--` that ends Cursio's own options.
fn with_unspoken(command: &str) -> String {
    command.replacen(" -- ", " --unspoken -- ", 1)
}

/// The line that begins a Thread of this agent anew, with no session to go back to, when the saved record says how: a custom agent's own `acp` line (the one `decide` rebuilds
/// with `--resume`, without it), else the product's line with the words the Thread was begun with (`Product::chat_with_args`). None where neither is known.
fn begin_anew_line(saved: &SavedAgent, rule: Rule, label: &str) -> Option<String> {
    if let Some((_, after_dash)) = saved.command.as_deref().filter(|_| saved.chat).and_then(custom_acp_after_dash_dash) {
        return Some(format!("\"$CURSIO_BIN\" acp --name \"{label}\" -- {after_dash}"));
    }
    let product = saved.product.or_else(|| Product::named(&saved.agent))?;
    product.chat_with_words(None, &carried_words(saved, product, rule).words)
}

/// What a restart brings back of the line that `saved` was started with, under `rule`: the agent's own flags of it (the wrapper, the program and any session that the line named are
/// the line's own and are taken out), and the flags that were left out because they can widen the agent. The saved line is read and never rewritten. A line that a shell would not read
/// (a quote that is not closed) is cut at its spaces, as it always was.
fn carried_words(saved: &SavedAgent, product: Product, rule: Rule) -> Resumed {
    let line = saved.command.as_deref().unwrap_or_default();
    let words: Vec<String> = restart_words::shell_words(line).unwrap_or_else(|| split_command_words(line).into_iter().map(str::to_string).collect());
    restart_words::resume_words(product.spec(), rule, &product.preserve_native_args(&words))
}

/// The flags of the line of `saved` that a restart leaves out under `rule` because they can widen the agent, as they were typed: what the pane says (`left_out_note`). None for a Thread
/// that a custom agent's own line starts, which is no list of flags of a card, and for an agent that no card describes.
pub(crate) fn left_out_of(saved: &SavedAgent, rule: Rule) -> Vec<String> {
    if saved.chat && saved.command.as_deref().and_then(custom_acp_after_dash_dash).is_some() {
        return Vec::new();
    }
    match saved.product.or_else(|| Product::named(&saved.agent)) {
        Some(product) => carried_words(saved, product, rule).left_out,
        None => Vec::new(),
    }
}

/// The one quiet line that says what a restart left out of an agent's line: `Came back without --FLAG. Keep it in Settings.` Several flags are named up to three, then `and others`.
/// None where nothing was left out.
pub(crate) fn left_out_note(flags: &[String]) -> Option<String> {
    match flags {
        [] => None,
        [one] => Some(tr_f!("Came back without {flag}. Keep it in Settings.", flag = one)),
        [a, b, c] => Some(tr_f!("Came back without {flags}. Keep them in Settings.", flags = crate::firstrun::and_list(&[a.as_str(), b.as_str(), c.as_str()]))),
        [a, b] => Some(tr_f!("Came back without {flags}. Keep them in Settings.", flags = crate::firstrun::and_list(&[a.as_str(), b.as_str()]))),
        [a, b, c, ..] => Some(tr_f!("Came back without {flags} and others. Keep them in Settings.", flags = format!("{a}, {b}, {c}"))),
    }
}

/// Whether anything was said in the Thread (`SavedAgent::spoken`): a message of the person's is in it, queued or sent, or it went back to a session (told, or still being
/// asked for), which has what was said in it. A Thread that is up and has none of these holds the id of a session that its agent has not filed yet.
pub(crate) fn thread_spoken(log: &crate::chat::ChatLog) -> bool {
    crate::chat_states::something_was_asked(log) || log.resumed.is_some() || (!log.ready && log.session.is_some())
}

/// What a pane that was not started says in the place of its agent (`unstarted_of`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Unstarted {
    /// One quiet selectable note in the shell, a line or two (what happened, then the cause): a screen, or an agent that never said which session it was in.
    Line(String),
    /// A Thread that could not be brought back stands as the Thread of an agent that could not be opened, with its card and the ways out of it
    /// (`Terminal::fail_to_open`): who it is with, the line it was started with (what `Try again` begins from) and why it was not brought back.
    Card { who: String, command: Option<String>, why: crate::chat_states::NotBroughtBack },
}

/// What a decision that starts nothing leaves in the pane: a Thread whose session is gone or whose agent is not installed is the card of one that did not open (the same
/// failure by hand has it); every other pane is left a shell with its one line, as it always was. None where something is started.
pub(crate) fn unstarted_of(saved: &SavedAgent, action: &WhatToDo) -> Option<Unstarted> {
    use crate::chat_states::NotBroughtBack;
    let card = |who: &String, why: NotBroughtBack| Unstarted::Card { who: who.clone(), command: saved.command.clone(), why };
    match action {
        WhatToDo::MissingSession { label, session, .. } if saved.chat => Some(card(label, NotBroughtBack::SessionGone(session.clone()))),
        WhatToDo::MissingCommand { label, binary, .. } if saved.chat => Some(card(label, NotBroughtBack::NotInstalled(binary.clone()))),
        WhatToDo::GuessOnly { note, .. } | WhatToDo::MissingCommand { note, .. } | WhatToDo::MissingSession { note, .. } => Some(Unstarted::Line(note.clone())),
        WhatToDo::Screen { .. } | WhatToDo::Chat { .. } | WhatToDo::Fresh { .. } | WhatToDo::Blank { .. } => None,
    }
}

/// Leaves `unstarted` in the pane of `terminal`: its one line, or its card (`cwd` is the folder the Thread worked in).
pub(crate) fn leave_in_pane(terminal: &mut crate::terminal::Terminal, unstarted: &Unstarted, cwd: &str, cx: &mut Context<crate::terminal::Terminal>) {
    match unstarted {
        Unstarted::Line(note) => terminal.note_quiet_line(note, cx),
        Unstarted::Card { who, command, why } => {
            terminal.fail_to_open(&crate::chat_states::not_brought_back_events(who, cwd, why), command.as_deref(), cx);
        }
    }
}

/// The record that a Thread begun anew (`WhatToDo::Blank`) is kept under until it says a session of its own: the id it held belongs to the session that was never filed, and the
/// pane must not be told that it goes back to it.
pub(crate) fn begun_anew_record(saved: &SavedAgent) -> SavedAgent {
    SavedAgent { session: None, ..saved.clone() }
}

/// Whether the rows kept for `session` (`chat_kept`) still hold the pointer that the person's first message carries: the Thread went on with another
/// agent and has not been spoken to since.
pub(crate) fn pointer_waits_in_kept_rows(session: &str) -> bool {
    crate::chat_kept::load(session).is_some_and(|kept| kept.pointer.is_some())
}

/// The three notes of a pane that was not started say what happened and the one thing to do, and the cause on a line of its own below.
pub(crate) fn guess_only_note(label: &str) -> String {
    let hint = crate::terminal::open_sessions_hint();
    let line = tr_f!("{label} was running here before the restart. To pick a session, {hint}.", label = label, hint = hint);
    format!("{line}\n{}", tr!("No session ID was reported."))
}

pub(crate) fn missing_command_note(label: &str, binary: &str) -> String {
    let hint = crate::terminal::open_sessions_hint();
    let line = tr_f!("{label} could not be resumed. Install `{binary}`, or {hint}.", label = label, binary = binary, hint = hint);
    format!("{line}\n{}", tr_f!("`{binary}` was not found on PATH.", binary = binary))
}

pub(crate) fn missing_session_note(label: &str, session: &str) -> String {
    crate::terminal::session_gone_note(label, session)
}

/// The note of a switch of agent that a pane's Thread begins with, which the agent's own session does not hold (`ChatLog::seam`): the one in the Thread's
/// rows, or, in a pane that shows the agent's own screen now, the one that was handed to it when it took the Thread's place. A new pane for the same
/// Thread (a tab that is brought back, the other form of the agent) is given it (`Terminal::pending_seam`), and the Thread that is told its session puts
/// it above the pointer. A Thread that is shown at once (`Terminal::begin_thread_view`) has taken the pane's note into its log by the time the pointer is
/// told, and a switch that comes in those moments finds it there (`ChatLog::seam`).
pub(super) fn seam_of_terminal(terminal: &Terminal) -> Option<String> {
    terminal
        .chat()
        .and_then(|chat| chat.items.memo(crate::chat::filed_rows::SEAM, crate::chat_ui::carried::seam_of).or_else(|| chat.seam.clone()))
        .or_else(|| terminal.pending_seam.clone())
}

/// What a new pane is given to start again the agent of a Thread whose program ended, in the place of that Thread (`Resume thread`):
/// the command the Thread was started with (its `--tools` and its `--name` stay), going back to `session` with `session/load`; a Thread
/// that had no session yet (it ended before its first turn) starts a new one with the same command. A caller that has no command of the
/// Thread and asks with none is given the agent's own line by its name, which is the line of another program: `Resume Thread` and
/// `Continue in a copy` never ask so (`Workspace::resume_thread_here`), for a Thread whose command is not known is not begun by a guess.
/// None where the agent is not known, or the session is not an id that can be typed.
pub(crate) fn resume_in_place_line(chat_command: Option<&str>, who: &str, session: Option<&str>) -> Option<String> {
    let session = session.map(str::trim).filter(|id| !id.is_empty());
    match (chat_command.map(str::trim).filter(|command| !command.is_empty()), session) {
        (Some(command), None) => Some(command.to_string()),
        (Some(command), Some(id)) => {
            if !crate::sessions::valid_session_id(id) {
                return None;
            }
            // Cursio's own words end at the first ` -- `, and what follows is the agent's.
            let at = command.find(" -- ")?;
            Some(format!("{} --resume {id}{}", &command[..at], &command[at..]))
        }
        (None, session) => Product::named(who)?.chat(session),
    }
}

/// What a new pane is given to ask again for the fork that a pane was started to make and that made no session of its own (`Try again` on a Thread whose agent would not fork): the command that
/// the Thread keeps (its `--tools` and its `--name` stay) with the same `--fork` of the same session, and the same `--fork-point` where it forked at a message. `started` is the line the pane was
/// started with, for the line that the Thread keeps is the one that begins a FRESH conversation (`fresh_chat_command`), and run again as it is it would begin a new session that holds nothing of
/// the one that was to be forked, in a tab that is still called its fork. None where the pane forked nothing, or the session or the message is not what can be typed.
pub(crate) fn fork_again_line(chat_command: Option<&str>, started: Option<&str>) -> Option<String> {
    let (source, point) = crate::agents::fork_asked_by(started?)?;
    match point {
        Some(word) => crate::chat_restart::fork_at::line(chat_command?.trim(), source, &crate::acp::ForkPoint::from_flag_word(word)?),
        None => fork_in_place_line(chat_command, "", Some(source)),
    }
}

/// What the window put in the Thread of a pane before its agent was up, when that Thread is a fork at a message (`restart_by_fork`, `fork_at_message`): every row of it that the agent said nothing of (each
/// with the agent that the Thread keeps for it, so that what another agent said stays that agent's), and whether the note of how it went back stands in it. An agent is told no history of a fork at a message, so these rows
/// are all that the Thread shows of the session it is the fork of, and a Thread that asks for the fork again is given them again (`Workspace::resume_thread_here`). The note is what tells a branch that was
/// made from an edit, whose rows stand above its session, from one made at a message, whose rows do not.
fn begun_with(log: &crate::chat::ChatLog) -> (Vec<(crate::chat::Item, String)>, bool) {
    let mut rows = crate::chat_restart::seed(&log.items, log.items.len()).by_authors(log);
    let note = log.items.iter().any(|item| matches!(item, crate::chat::Item::Note { text, bad: false } if text == crate::chat_restart::FORK_NOTE));
    if !note {
        // A fork at a message carries its rows with an author only as far as the rows of another agent reach (`Workspace::fork_pane_from`): what comes after them is the Thread's own agent's.
        let own = log.who.trim();
        let reach = rows.iter().rposition(|(_, by)| by.trim() != own).map_or(0, |last| last + 1);
        for (_, by) in rows.iter_mut().skip(reach) {
            by.clear();
        }
    }
    (rows, note)
}

/// What a new pane is given to fork a held session in the place of the Thread that could not open it (`Continue in a copy`):
/// the command the Thread was started with (its `--tools` and its `--name` stay), with `--fork <session>` before ` -- `, or
/// the agent's own chat command with `--fork <session>`. None where the agent is not known or the session is not a valid id.
pub(crate) fn fork_in_place_line(chat_command: Option<&str>, who: &str, session: Option<&str>) -> Option<String> {
    let id = session.map(str::trim).filter(|id| !id.is_empty() && crate::sessions::valid_session_id(id))?;
    match chat_command.map(str::trim).filter(|command| !command.is_empty()) {
        Some(command) => {
            let at = command.find(" -- ")?;
            Some(format!("{} --fork {id}{}", &command[..at], &command[at..]))
        }
        None => {
            let chat = Product::named(who)?.chat(Some(id))?;
            Some(chat.replacen(&format!(" --resume {id}"), &format!(" --fork {id}"), 1))
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RestartBlock {
    Changed,
    Owner,
    Draft,
    Question,
    LaunchDenied,
    Model,
    Login,
    Busy,
    Resume(&'static str),
    Loading,
    Duplicate,
    History,
    Access,
    Enable,
    Install,
    SignIn,
    Repair,
    Agent,
    Missing,
    Adapter,
    Tools,
    Policy,
    NoTools,
    Ceiling,
}

enum ThreadReturn {
    Ordinary,
    Refuse,
    Assistant { line: String, folder: PathBuf, session: String },
}

// A layout may supply a ceiling for an existing engine only. It cannot
// identify a conversation or provide a command for a new process.
fn matching_attachment<'a>(attachment: Option<&'a (String, String, String)>, live: bool, session: &str,
    agent: &str, reported: Option<&str>, record: Option<&str>) -> Option<&'a str> {
    let (provider, original, line) = attachment?;
    if !live || agent.is_empty() || session.is_empty() || reported != Some(session) || original != session || provider != agent
        || record != Some(line.as_str()) {
        return None;
    }
    Some(line.trim_end_matches(['\r', '\n']))
}

pub(super) fn assistant_restart_command<'a>(terminal: &'a crate::terminal::Terminal, session: &str, live: bool) -> Option<&'a str> {
    if let Some(line) = terminal.chat_command() {
        return Some(line);
    }
    let log = terminal.chat()?;
    let provider = Product::named(&log.who).map_or(log.who.as_str(), |product| product.name());
    matching_attachment(terminal.attached_thread.as_ref(), live && log.ready, session, provider,
        log.session.as_deref(), terminal.record_line())
}

fn assistant_return_line(recorded: &str, current: &str, session: &str) -> Option<String> {
    // Never switch adapters on retry, even between two entries for the same
    // vendor. Keep the adapter's own flags on its side of the separator.
    if crate::agents::verified_chat_options(recorded)?.0 != crate::agents::verified_chat_options(current)?.0
        || session.trim() != session || !crate::sessions::valid_session_id(session)
    {
        return None;
    }
    resume_in_place_line(Some(current), "", Some(session))
}

fn limited_assistant_return(saved: &str, current: &str, session: &str, limit: crate::config::ChatTools) -> Result<String, RestartBlock> {
    let mut line = assistant_return_line(saved, current, session).ok_or(RestartBlock::Adapter)?;
    if crate::agents::saved_tools_scope(saved).is_some() {
        crate::agents::cap_restored_tools(saved, &mut line, limit);
        return Ok(line);
    }
    // An omitted level starts ACP without tools. Pin that absence before
    // line_for_new_pane can inject today's defaults.
    super::assistant_toolbox::access::without_tools(line).ok_or(RestartBlock::Tools)
}

fn return_words(items: &[crate::chat::Item]) -> Vec<crate::chat::PreviewRow> {
    use crate::chat::{Item, PreviewRow};
    items.iter().filter_map(|item| {
        let (user, text) = match item {
            Item::User { text, queued: false, .. } => (true, text),
            Item::Said(text) => (false, text),
            _ => return None,
        };
        Some(PreviewRow { user, text: text.clone(), at: None })
    }).collect()
}

#[cfg(test)]
#[path = "assistant_resume_tests.rs"]
mod assistant_resume_tests;

impl Workspace {
    fn thread_return(&self, id: PaneId, asked: Option<&str>, cx: &gpui_kit::App) -> ThreadReturn {
        self.checked_thread_return(id, asked, false, None, cx).unwrap_or(ThreadReturn::Refuse)
    }

    pub(super) fn assistant_return_scope(
        &self, pane: PaneId, session: &str, live: bool,
        target: &crate::chat_ui::assistant_command::Target, policy: &super::assistant_toolbox::access::Policy,
        cx: &gpui_kit::App) -> Result<(String, String), RestartBlock> {
        let ThreadReturn::Assistant { line, .. } = self.checked_thread_return(pane, Some(session), live, Some((target, policy)), cx)? else {
            return Err(RestartBlock::Owner);
        };
        let scope = crate::agents::verified_chat_options(&line).ok_or(RestartBlock::Tools)?.1.unwrap_or("none");
        Ok((scope.to_owned(), line))
    }

    fn checked_thread_return(&self, id: PaneId, asked: Option<&str>, live: bool,
        reviewed: Option<(&crate::chat_ui::assistant_command::Target, &super::assistant_toolbox::access::Policy)>,
        cx: &gpui_kit::App,
    ) -> Result<ThreadReturn, RestartBlock> {
        use crate::assistants::agent::{Facts, Next, Part};
        use crate::assistants::binding::Identity;
        use crate::assistants::permit::{Ask, Refused};
        use ThreadReturn::*;

        let pane = self.panes.get(&id).ok_or(RestartBlock::Changed)?;
        if self.machine.is_some() { return Ok(Ordinary) }
        let terminal = pane.terminal.read(cx);
        let known = terminal.session();
        let snapshot = self.assistants.store.read();
        let claimed = |session: &str| snapshot.all().iter().any(|one| one.bindings.iter()
            .any(|tie| tie.conversation.as_deref() == Some(session)));
        if !crate::assistants::opening::readable(&snapshot) || self.assistant_waits_for_tie(id) {
            return Err(RestartBlock::Owner);
        }
        if !known.is_some_and(claimed) && !asked.is_some_and(claimed) && terminal.draft_scope().is_none() {
            return Ok(Ordinary);
        }
        let Some(session) = known else { return Err(RestartBlock::Owner) };
        if asked.is_some_and(|target| target != session) {
            return Err(RestartBlock::Changed);
        }
        if live && Self::session_at_work(terminal) != Some(session) {
            return Err(RestartBlock::Changed);
        }
        if !self.single_local_session(session, live, cx) {
            return Err(RestartBlock::Duplicate);
        }
        let Some(owner) = self.tie_of_pane(id, &snapshot, cx) else { return Err(RestartBlock::Owner) };
        let scope = format!("{}:{}", owner.assistant.as_str(), owner.project.as_str());
        if terminal.draft_scope().is_some_and(|prior| prior != scope.as_str()) {
            return Err(RestartBlock::Owner);
        }
        let Some(binding) = owner.binding else { return Err(RestartBlock::Owner) };
        if let Some((target, _)) = reviewed
            && (owner.assistant.as_str() != target.assistant || owner.project.as_str() != target.project
                || target.binding.as_deref() != Some(binding.as_str())) {
            return Err(RestartBlock::Owner);
        }
        let Some(one) = snapshot.get(&owner.assistant) else { return Err(RestartBlock::Owner) };
        let Some(folder) = terminal.chat().and_then(|log| log.folder()) else { return Err(RestartBlock::Owner) };
        if !self.assistant_resume_row(&owner.agent, session).is_ok_and(|row| row.is_none_or(|past| {
            !past.archived && one.check_use("", &past.cwd).is_ok_and(|clear| clear.project == owner.project)
        })) {
            return Err(RestartBlock::History);
        }
        let health = self.assistant_health_of(&owner.agent);
        let facts = match &health {
            Some((health, off)) => Facts { health: Some(health), switched_off: *off, ..Facts::default() },
            None => Facts::default(),
        };
        let who = Identity { host: String::new(), agent: owner.agent.clone(), account: String::new() };
        let permit = snapshot.permit(&Ask {
            assistant: &owner.assistant, part: Part::Talks, folder: &folder, who: &who, binding: Some(&binding), facts: &facts,
        }).map_err(|reason| match reason {
            Refused::Agent(stop) => match stop.next {
                Next::PickAgent => RestartBlock::Agent,
                Next::TurnOn => RestartBlock::Enable,
                Next::Install => RestartBlock::Install,
                Next::SignIn => RestartBlock::SignIn,
                Next::Repair => RestartBlock::Repair,
                Next::PickModel => RestartBlock::Model,
            },
            Refused::OtherAgent { .. } => RestartBlock::Agent,
            Refused::Place(_) => RestartBlock::Access,
            Refused::Assistant(_) | Refused::Binding(_) => RestartBlock::Owner,
        })?;
        let folder = permit.cleared.folder.clone();
        let entry = self.assistant_entry(&owner.agent).ok_or(RestartBlock::Agent)?;
        let saved = assistant_restart_command(terminal, session, live).ok_or(RestartBlock::Missing)?;
        let current = self.assistant_launch_line(&entry, &one.talks);
        let limit = self.tools_for_line(Some(&folder), saved);
        let line = limited_assistant_return(saved, &current, session, limit)?;
        // Apply the assistant's block last so a former grant cannot override a new denial.
        let line = match reviewed {
            Some((_, policy)) => super::assistant_toolbox::access::restrict_line(Ok(policy.clone()), line),
            None => super::assistant_toolbox::access::launch(one.id.as_str(), line),
        }.ok_or(RestartBlock::Tools)?;
        Ok(Assistant { line, folder, session: session.to_owned() })
    }

    fn unbound_launch(&self, id: PaneId, cx: &gpui_kit::App) -> bool {
        self.panes.get(&id).is_some_and(|pane| pane.terminal.read(cx).session().is_none())
            && self.tie_of_pane(id, &self.assistants.store.read(), cx).is_some()
    }

    /// Reopening a Bot after a failed restore can leave another failed view of
    /// the very same binding. Capture its identity before start_over retires it.
    fn failed_restore_views(&self, id: PaneId, session: &str, cx: &gpui_kit::App) -> Vec<PaneId> {
        let snapshot = self.assistants.store.read();
        let Some(owner) = self.tie_of_pane(id, &snapshot, cx).filter(|tie| tie.binding.is_some()) else { return Vec::new() };
        let failed = |pane: PaneId| self.panes.get(&pane).is_some_and(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.session() == Some(session) && terminal.chat().is_some_and(|log| {
                if !crate::thread_states::did_not_open(log) { return false }
                let (reason, _) = crate::thread_states::failure_of(log);
                reason == crate::acp::ASSISTANT_RESUME_UNAVAILABLE || crate::thread_states::says_session_gone(&reason)
            })
        });
        if !failed(id) { return Vec::new() }
        let scope = format!("{}:{}", owner.assistant.as_str(), owner.project.as_str());
        self.tabs.iter().filter_map(|tab| {
            let other = tab.focused;
            if other == id || !failed(other) || tab.pinned || self.is_locked(tab)
                || self.float.panes(tab).len() != 1 || self.tie_of_pane(other, &snapshot, cx).as_ref() != Some(&owner)
            {
                return None;
            }
            // Never discard a draft, pending message, or a previous conversation with rows.
            let pane = self.panes.get(&other)?;
            let terminal = pane.terminal.read(cx);
            let log = terminal.chat()?;
            if terminal.draft_scope().is_some_and(|prior| prior != scope.as_str())
                || !crate::thread_states::said_nothing(log) || !terminal.carried_sessions().is_empty()
                || terminal.resume_refusal().is_some() || !terminal.pending_words.is_empty()
                || pane.chat.as_ref().is_some_and(|chat| !chat.read(cx).can_restore_assistant_draft(cx))
            {
                return None;
            }
            Some(other)
        }).collect()
    }

    /// None refuses the restart. Only a successful replacement can retire stale views.
    pub(super) fn may_begin_after_loss(&mut self, id: PaneId, cx: &mut Context<Self>) -> Option<Vec<PaneId>> {
        if self.assistant_waits_for_tie(id) {
            return self.unbound_launch(id, cx).then(Vec::new);
        }
        match self.thread_return(id, None, cx) {
            ThreadReturn::Ordinary => return Some(Vec::new()),
            ThreadReturn::Assistant { session, .. } => {
                let stale = self.failed_restore_views(id, &session, cx);
                self.assistant_thread_left(id, cx);
                return self.assistant_waits_for_tie(id).then_some(stale);
            }
            ThreadReturn::Refuse => {}
        }
        self.say_here(tr!("Check the assistant's agent and Project, then try again.").to_string(), true, cx);
        None
    }

    pub(super) fn resume_assistant_here(&mut self, id: PaneId, asked: Option<&str>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // A first launch can fail before the adapter names any session.
        // Retry only that pending launch. An uncommitted id must never be
        // treated as a request to create another conversation.
        if self.assistant_waits_for_tie(id) {
            let Some(pane) = self.panes.get(&id) else { return true };
            let terminal = pane.terminal.clone();
            if let Some(words) = terminal.read(cx).resume_refusal() {
                terminal.update(cx, |terminal, cx| terminal.note(words, cx));
            } else if asked.is_none() && self.unbound_launch(id, cx) {
                self.begin_resume(id, None, None, window, cx, |this, window, cx| {
                    this.new_chat_in_place(id, window, cx)
                });
            } else {
                self.say_here(tr!("Wait until the assistant is idle and try again.").to_string(), true, cx);
            }
            return true;
        }
        let target = self.thread_return(id, asked, cx);
        if matches!(target, ThreadReturn::Ordinary) { return false }
        let Some(pane) = self.panes.get(&id) else { return true };
        let terminal = pane.terminal.clone();
        if let Some(words) = terminal.read(cx).resume_refusal() {
            terminal.update(cx, |terminal, cx| terminal.note(words, cx));
            return true;
        }
        let ThreadReturn::Assistant { line, folder, session } = target else {
            self.say_here(tr!("Check the assistant's agent and Project, then try again.").to_string(), true, cx);
            return true;
        };
        // Resume-only adapters need local rows. A load replaces the preview.
        // Never feed the transcript or the interrupted turn to the composer.
        let Some(log) = terminal.read(cx).chat() else { return true };
        let rows = terminal.read(cx).return_history.as_ref()
            .filter(|(expected, _)| expected == &session)
            .map_or_else(|| return_words(&log.items), |(_, rows)| rows.clone());
        let died = crate::chat_ui::continue_where::died_in_a_turn(log);
        let new = self.begin_resume(id, Some(&session), Some(&session), window, cx, |this, window, cx| {
            this.replace_pane(id, format!("{line}\r"), Some(folder), Some(session.clone()), window, cx)
        });
        if let Some(pane) = new.and_then(|new| self.panes.get(&new)) {
            pane.terminal.update(cx, |terminal, _| {
                terminal.return_history = Some((session, rows));
                terminal.continue_offer = died;
            });
        }
        true
    }

    /// The folder that a Thread begun again in the place of the one in the pane `id` is started in (`Resume Thread`, `Try again`, `Continue in a copy`): the folder the Thread
    /// worked in, as its agent said it (`ChatLog::folder`), and else the one the pane's shell was last seen in. The shell's is where the pane's program stood, and a pane whose
    /// folder is gone stands where the server is (`pty::spawn` leaves a folder that is no directory out), which is no place for an agent to look for its session: the request
    /// carried that folder and the agent stopped at once (b2246). A Thread of another computer says a folder of that one's disk, which `folder` would read under the home
    /// of this one: its shell's is the only folder that means anything there.
    pub(super) fn begun_again_in(&self, id: PaneId, cx: &gpui_kit::App) -> Option<PathBuf> {
        let terminal = self.panes.get(&id)?.terminal.read(cx);
        terminal.chat().and_then(crate::chat::ChatLog::folder).filter(|_| self.machine.is_none()).or_else(|| terminal.cwd.clone())
    }

    /// `Resume thread` in the band of a Thread whose program ended: the same agent is started again in the same place (the same tab,
    /// room, neighbours and mark, as the Thread | Terminal switch does it), going back to the session the Thread was in (`session`, as the
    /// band knew it; the pane's own where the band had none), and the loading state shows while it opens. The old pane goes with its
    /// shell, so a pane whose shell has something else to do, or that cannot be reached, is not touched: the Thread says so in one line
    /// and keeps its band (`Terminal::resume_refusal`). A Thread that ends again has its band again: one press is one try.
    pub(super) fn resume_thread_here(&mut self, id: PaneId, session: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return;
        };
        let cwd = self.begun_again_in(id, cx);
        let (refusal, command, started, who, known, died, begun) = {
            let terminal = terminal.read(cx);
            (
                terminal.resume_refusal(),
                terminal.chat_command().map(str::to_string),
                terminal.initial_command().map(str::to_string),
                terminal.chat().map(|log| log.who.clone()).unwrap_or_default(),
                terminal.session().map(str::to_string),
                terminal.chat().is_some_and(crate::chat_ui::continue_where::died_in_a_turn),
                terminal.chat().map(begun_with),
            )
        };
        let session = session.or(known);
        // A fork that made no session of its own is asked for again as the fork that it was, of the same session: the line that the pane keeps would begin a new session in its place.
        let again = if session.is_none() { fork_again_line(command.as_deref(), started.as_deref()) } else { None };
        let forked_again = again.is_some();
        // A fork at a message is told no history by its agent (the window put the rows up to that message in its Thread before it started): the Thread that asks again is put them again, or it would stand
        // empty over a session that holds them.
        let at_a_message = forked_again && started.as_deref().and_then(crate::agents::fork_asked_by).is_some_and(|(_, point)| point.is_some());
        // Only the line that began the Thread begins it again, with its adapter, its words and its tools. A Thread whose line this window never had (one that a server began, which no window typed) is not
        // begun by the name of its agent: that is the agent's own program, with the access it has by default, and may be no part of what was asked for. The Thread says so and keeps its band.
        let said = match (refusal, again.or_else(|| command.as_deref().and_then(|line| resume_in_place_line(Some(line), &who, session.as_deref())))) {
            (Some(words), _) => Some(words),
            (None, Some(line)) => {
                let new = if forked_again {
                    // The fork is asked for again in the place of the Thread as the first one was (`restart_by_fork`): what is written in the field, with the words of the edit that no agent took and the files that go
                    // with them, and what waited for the agent, go on with the Thread; the folders of its Project are the ones it was begun with and no others (`keep_project_folders`); and nothing is said to the
                    // agent in the person's place. A branch made from an edit has its rows above its session and the note of how it went back; one made at a message, only the rows (`fork_at_message`).
                    let (rows, noted) = begun.filter(|_| at_a_message).unwrap_or_default();
                    let (above, apart) = if noted { (rows, Vec::new()) } else { (Vec::new(), rows) };
                    let note = if noted { crate::chat_restart::FORK_NOTE.to_string() } else { String::new() };
                    let new = self.replace_chat_in_pane(id, &line, cwd, who, &above, note, None, None, window, cx);
                    if let Some(pane) = new.and_then(|new| self.panes.get(&new)) {
                        pane.terminal.update(cx, |terminal, cx| {
                            for (item, by) in &apart {
                                terminal.chat_put_said_by(item.clone(), by, cx);
                            }
                        });
                    }
                    new
                } else {
                    // What waited in the strip for the agent that never came up waits for this one (`begin_again_keeping_held`).
                    self.begin_resume(id, session.as_deref(), session.as_deref(), window, cx, |this, window, cx| this.replace_pane(id, format!("{line}\r"), cwd, session.clone(), window, cx))
                };
                // An omp that died in the middle of a turn is offered `Continue where it stopped` in the Thread that takes its place (`continue_where.rs`, D5).
                if died && let Some(pane) = new.and_then(|new| self.panes.get(&new)) {
                    pane.terminal.update(cx, |terminal, _| terminal.continue_offer = true);
                }
                None
            }
            (None, None) => Some(tr!(crate::chat_states::NOT_RESUMED_UNKNOWN)),
        };
        if let Some(words) = said {
            terminal.update(cx, |terminal, cx| terminal.note(words, cx));
        }
    }

    /// `Continue in a copy` on the waiting or failed card of a held session: starts a forked copy (`--fork`) of the session in this
    /// pane's place (same tab, room, neighbours and mark), without marking the new pane as resuming the old session id.
    pub(super) fn fork_thread_here(&mut self, id: PaneId, session: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(terminal) = self.panes.get(&id).map(|pane| pane.terminal.clone()) else {
            return;
        };
        let cwd = self.begun_again_in(id, cx);
        let (refusal, command, who, known) = {
            let terminal = terminal.read(cx);
            (
                terminal.resume_refusal(),
                terminal.chat_command().map(str::to_string),
                terminal.chat().map(|log| log.who.clone()).unwrap_or_default(),
                terminal.session().map(str::to_string),
            )
        };
        let session = session.or(known);
        // A copy is begun by the line of the Thread it is a copy of, as `resume_thread_here` begins it again, and never by the name of its agent.
        let said = match (refusal, command.as_deref().and_then(|line| fork_in_place_line(Some(line), &who, session.as_deref()))) {
            (Some(words), _) => Some(words),
            (None, Some(line)) => {
                self.begin_again_keeping_held(id, window, cx, |this, window, cx| this.replace_pane(id, format!("{line}\r"), cwd, None, window, cx));
                None
            }
            (None, None) => Some(tr!(crate::chat_states::NOT_RESUMED_UNKNOWN)),
        };
        if let Some(words) = said {
            terminal.update(cx, |terminal, cx| terminal.note(words, cx));
        }
    }
}

/// Extracts `(binary, full_tail_after_dash_dash)` when `command` is a `cursio acp ... -- <custom>` command whose adapter after
/// `--` is not one of the built-in `Product` adapters (`npx`, `omp`, `cursor-agent`, `opencode`, `gemini`, `dsh`).
fn custom_acp_after_dash_dash(command: &str) -> Option<(&str, &str)> {
    let (before, after) = command.split_once(" -- ")?;
    if !split_command_words(before).contains(&"acp") {
        return None;
    }
    let after = after.trim();
    let first = split_command_words(after).into_iter().next()?;
    let unquoted = first.trim_matches(['"', '\'']);
    let has_path = names_a_place(unquoted);
    let base = first_command_binary(after)?;
    if !has_path && is_product_acp_binary(base) {
        return None;
    }
    Some((base, after))
}

fn is_product_acp_binary(base: &str) -> bool {
    Product::all().iter().copied().any(|product| {
        product
            .adapter()
            .and_then(|(_, cmd)| first_command_binary(cmd))
            .is_some_and(|adapter_bin| adapter_bin.eq_ignore_ascii_case(base))
    })
}

/// Whether a word of a command line names a place (`/opt/tools/adapter`, `C:\tools\adapter.exe`) and not a program to be looked for on `PATH`:
/// it has a separator of the system in it, and a Windows has two of them.
fn names_a_place(word: &str) -> bool {
    word.contains(crate::os_paths::separators())
}

/// Whether the program that a line of a carried-on Thread names by a place is there. A click asks this, and the place may lie on a disk that does not answer: it is asked on a thread of the disk's own and
/// waited for a blink (`stuck_disk`), and a place that did not answer is not known to be gone, so the line is not refused for it.
fn first_command_path_exists(command: &str) -> bool {
    let Some(word) = split_command_words(command).into_iter().next() else {
        return false;
    };
    let word = word.trim_matches(['"', '\'']);
    names_a_place(word) && crate::stuck_disk::is_file_in("adapter", Path::new(word)).unwrap_or(true)
}

#[cfg(test)]
impl Workspace {
    pub(crate) fn custom_acp_after_dash_dash_for_test(command: &str) -> Option<(&str, &str)> {
        if let Some(bin) = command.strip_prefix("\"$CURSIO_BIN\" acp -- ")
            && !bin.contains(' ')
            && !bin.contains('/')
            && crate::vendors::by_binary(bin).is_some()
        {
            return None;
        }
        custom_acp_after_dash_dash(command)
    }
}

fn first_command_binary(command: &str) -> Option<&str> {
    let word = split_command_words(command).into_iter().next()?;
    let word = word.trim_matches(['"', '\'']);
    let base = crate::os_paths::last_part(word);
    (!base.is_empty()).then_some(base)
}

fn split_command_words(command: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut rest = command.trim_start();
    while !rest.is_empty() {
        let first = rest.as_bytes()[0];
        if first == b'"' || first == b'\'' {
            let quote = first as char;
            let after_open = &rest[1..];
            if let Some(end) = after_open.find(quote) {
                let token_len = 1 + end + 1;
                out.push(&rest[..token_len]);
                rest = rest[token_len..].trim_start();
                continue;
            }
        }
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        out.push(&rest[..end]);
        rest = rest[end..].trim_start();
    }
    out
}

/// Maximum number of concurrent agent resumes allowed for a machine with `cores` CPU cores.
pub(crate) fn max_parallel_resumes(cores: usize) -> usize {
    cores.max(1)
}

/// Orders the panes that are resuming across tabs and assigns each its stagger delay:
/// - The active tab's panes come first (with its focused pane first if it is among them), followed by the remaining tabs in tab
///   order;
/// - Consecutive launches are spaced `RESUME_STAGGER` (700 ms) apart, and wave concurrency is capped by `cores`
///   (`max_parallel_resumes(cores)`).
pub(crate) fn plan_stagger(
    active_tab: usize,
    tabs: &[(Option<PaneId>, Vec<PaneId>)],
    cores: usize,
) -> Vec<(PaneId, Duration)> {
    let cap = max_parallel_resumes(cores);
    let mut ordered: Vec<PaneId> = Vec::new();
    let push_tab = |focused: Option<PaneId>, panes: &[PaneId], out: &mut Vec<PaneId>| {
        if let Some(f) = focused
            && panes.contains(&f)
            && !out.contains(&f)
        {
            out.push(f);
        }
        for &id in panes {
            if !out.contains(&id) {
                out.push(id);
            }
        }
    };
    if let Some((focused, panes)) = tabs.get(active_tab) {
        push_tab(*focused, panes, &mut ordered);
    }
    for (ix, (focused, panes)) in tabs.iter().enumerate() {
        if ix != active_tab {
            push_tab(*focused, panes, &mut ordered);
        }
    }
    ordered
        .into_iter()
        .enumerate()
        .map(|(ix, pane)| {
            let wave = ix / cap;
            let step = ix.max(wave * cap) as u32;
            (pane, RESUME_STAGGER * step)
        })
        .collect()
}

#[cfg(test)]
thread_local! {
    static CHECK_DISK_IN_TEST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The ids that a test says the agents have written. While it is set, `session_exists_on_disk` answers from it and looks at no folder of the
    /// person who runs the test (`sessions_on_disk`).
    static ON_DISK_IN_TEST: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}

/// A test says which sessions the agents have written, and nothing else is on disk: `session_exists_on_disk` answers from the list until the guard drops.
#[cfg(test)]
pub(crate) fn sessions_on_disk(ids: &[&str]) -> impl Drop {
    struct Put;
    impl Drop for Put {
        fn drop(&mut self) {
            ON_DISK_IN_TEST.with(|on_disk| *on_disk.borrow_mut() = None);
        }
    }
    ON_DISK_IN_TEST.with(|on_disk| *on_disk.borrow_mut() = Some(ids.iter().map(|id| id.to_string()).collect()));
    Put
}

/// A test says that the files of the agents are to be looked at (the homes that a test gave: `testkit::home::ThrowawayHome`, `accounts::accounts_dir_for_test`) until the guard drops; a test
/// that says nothing finds every session there.
#[cfg(test)]
pub(crate) fn disk_looked_at_in_test() -> impl Drop {
    struct Put;
    impl Drop for Put {
        fn drop(&mut self) {
            CHECK_DISK_IN_TEST.with(|looked| looked.set(false));
        }
    }
    CHECK_DISK_IN_TEST.with(|looked| looked.set(true));
    Put
}

/// Checks whether `session` of `product` still exists on disk when the agent's session storage directory (`Homes::here()`) is
/// present. When the agent's storage directory does not exist at all (e.g. a stand-in script in a test that never creates
/// `~/.claude`), returns `true` so the launch proceeds and any runtime `--resume` failure is caught by `carry_on_pending`.
pub(crate) fn session_exists_on_disk(product: Product, session: &str) -> bool {
    session_exists_in(crate::sessions::Homes::here, product, session)
}

/// `session_exists_on_disk` for the record `saved` of a pane that stood in `folder`, which is the question of a restart. A Thread goes back to its session on the account of its folder (`acp::cli`
/// puts it in the agent's environment): the one of the project that holds the folder, where that project has one of its own, and the one in use everywhere else. A session of another account is
/// not there for it, and one that lies with the account of its project is, whichever account is in use. A screen runs in the person's own shell, where no account is put, and is looked for as ever.
pub(crate) fn session_exists_for(saved: &SavedAgent, folder: Option<&Path>, product: Product, session: &str) -> bool {
    if saved.chat {
        // An interrupted turn may have reached the adapter before its
        // local index. Ask for the recorded session and let the adapter
        // report a failure through the existing recovery card.
        crate::sessions::interrupted_return(saved, product, session)
            || session_exists_in(|| crate::sessions::Homes::here_kept_for(folder), product, session)
    } else {
        session_exists_on_disk(product, session)
    }
}

/// Whether `session` of `product` is among the files of the agent in the homes that `homes` gives, which are only asked for where the disk is to be looked at.
pub(super) fn session_exists_in(homes: impl FnOnce() -> Option<crate::sessions::Homes>, product: Product, session: &str) -> bool {
    if !crate::sessions::valid_session_id(session) {
        return false;
    }
    #[cfg(test)]
    if let Some(written) = ON_DISK_IN_TEST.with(|on_disk| on_disk.borrow().clone()) {
        return written.iter().any(|id| id == session);
    }
    #[cfg(test)]
    if !CHECK_DISK_IN_TEST.with(std::cell::Cell::get) {
        return true;
    }
    let Some(store) = product.spec().sessions else {
        return true;
    };
    let Some(homes) = homes() else {
        return true;
    };
    store.session_exists(store.home_in(&homes), session)
}

/// The most options that a layout keeps for one screen (`SavedAgent::picks`): an agent has a handful, and a layout that names more is not one that a window wrote.
const MOST_PICKS: usize = 16;

/// When the program of the pane began, in seconds since the Unix epoch (`SavedAgent::began_at`).
fn began_secs(terminal: &crate::terminal::Terminal) -> Option<u64> {
    terminal.program_began().duration_since(UNIX_EPOCH).ok().map(|after| after.as_secs())
}

/// What the screen holds for the Thread it came from, as the layout keeps it (`SavedAgent::picks`): each option's id, category and value, and the first of its choices.
fn saved_picks(terminal: &crate::terminal::Terminal) -> Vec<crate::config::SavedPick> {
    let Some((_, settings)) = terminal.picks() else { return Vec::new() };
    settings
        .iter()
        .take(MOST_PICKS)
        .map(|setting| crate::config::SavedPick {
            id: setting.id.clone(),
            category: setting.category.clone(),
            current: setting.current.clone(),
            first: setting.choices.first().map(|choice| choice.value.clone()).unwrap_or_default(),
        })
        .collect()
}

/// How long the window waits for the agent of a Thread that came to be by a switch, to ask it for the picks that the Thread carries: ninety seconds, as
/// `fork_carry::carry_options_into` does (1,800 looks of 50 ms).
pub(super) const ASKED_FOR: Duration = Duration::from_secs(90);

/// What a Thread holds for the layout: the picks that came to it with its switch, for as long as its agent is not up and the window is still waiting for it. The window asks the agent
/// for them once it is up and not before (`fork_carry::carry_options_into`), so a layout saved until then is the only trace of them, and a window that restores it asks again. After
/// that they were asked, and what the Thread has is the agent's own word and the person's choices since; and a Thread that is not up long after it was made (woken from sleep, an agent
/// that went away and came back) holds picks that are no more than a choice the person may have changed: a layout must not take those back.
fn thread_picks(pane: &Pane, terminal: &crate::terminal::Terminal) -> Vec<crate::config::SavedPick> {
    let opening = terminal.chat().is_none_or(|log| !log.ready);
    if opening && pane.started.elapsed() < ASKED_FOR { saved_picks(terminal) } else { Vec::new() }
}

/// The options that a layout names for a pane, as the pane holds them (`Terminal::carries_picks`): each with its id, its category and its value, and the first of its choices.
fn held_settings(saved: &SavedAgent) -> Vec<crate::chat::Setting> {
    saved
        .picks
        .iter()
        .take(MOST_PICKS)
        .map(|pick| crate::chat::Setting {
            id: pick.id.clone(),
            name: pick.id.clone(),
            category: pick.category.clone(),
            current: pick.current.clone(),
            choices: if pick.first.is_empty() { Vec::new() } else { vec![crate::chat::Choose { value: pick.first.clone(), name: pick.first.clone(), note: String::new(), group: String::new() }] },
            note: String::new(),
        })
        .collect()
}

/// When the layout says that the program of a screen began: none for a Thread, and none for a number of seconds that no clock holds (a layout
/// that was written by hand or damaged), which the pane then goes without, as it does for a layout that kept none.
fn began_per_layout(saved: &SavedAgent) -> Option<SystemTime> {
    if saved.chat {
        return None;
    }
    saved.began_at.and_then(crate::asked::time_of_secs)
}

/// What a pane that was restored holds again from the agent the layout saved for it: for a screen and for a Thread, the name that the pane wore; for a screen, when its program began;
/// for a screen and for a Thread, the options that were picked (held for the agent the layout names, so that a pane whose agent was changed holds none). A screen holds the picks of the
/// Thread it came from, for the Thread that is to come back; a Thread holds the picks that it was still being asked for, and `Workspace::ask_restored_thread` asks for them.
pub(super) fn restore_held(terminal: &mut crate::terminal::Terminal, saved: &SavedAgent) {
    // The name that the pane wore (`SavedAgent::worn`) is put back for a Thread as for a screen: the session goes on wearing it, in whichever form it comes up, until a title that is a name.
    if let Some(name) = saved.worn.as_deref() {
        terminal.wears(name.to_string());
    }
    if let Some(at) = began_per_layout(saved) {
        terminal.began_at(at);
    }
    let settings = held_settings(saved);
    if let Some(agent) = saved.product.map(|product| product.key()).filter(|_| !settings.is_empty()) {
        terminal.carries_picks(agent, settings);
    }
}

/// The line that a Thread's program was started with, for a pane that this window attached to and did not start: the server holds the program and not the line it was begun with, so
/// without this the layout that the window saves next says the agent had none, and a start after the server is lost has no adapter to run for a custom agent's Thread (`decide_under`).
pub(super) fn keep_line_of(terminal: &mut crate::terminal::Terminal, saved: &SavedAgent) {
    if let Some(line) = saved.command.as_deref().filter(|_| saved.chat) {
        // Only the local same-server, unreplaced pane reaches this hook.
        // Pin the original record separately from chat_command: a layout is
        // never a command to run or a reason to resume an ended assistant.
        if let Some(session) = saved.session.as_deref().filter(|id| crate::sessions::valid_session_id(id))
            && !saved.agent.is_empty() && crate::agents::verified_chat_options(line).is_some() {
            terminal.attached_thread = Some((saved.agent.clone(), session.to_owned(), line.to_owned()));
        }
        terminal.keep_record_line(line.to_string());
    }
}

impl Workspace {
    /// A Thread that comes back from a layout that was saved while its agent was not up (`thread_picks`) is asked for the picks again once it is, as the Thread of a switch is
    /// (`carry_options_into`): the window that was closed in the middle had not asked yet, and the agent gives a session its own defaults.
    /// Nothing for a screen, which only holds the picks for the Thread that is to come back.
    pub(super) fn ask_restored_thread(&mut self, pane: PaneId, saved: &SavedAgent, window: &mut Window, cx: &mut Context<Self>) {
        if saved.chat {
            self.carry_options_into(pane, held_settings(saved), window, cx);
        }
    }

    /// What agent is in pane `id`, to be saved in `TabState.agents` for the next restart. A pane that went with its session server (`Terminal::lost`: the server was killed or ended under the window) is
    /// saved as what it held, as one that is up is: the layout that a window writes after the loss (when it is closed, or when anything else about the window changes) would otherwise say that every
    /// Thread was a plain shell, and the sessions that the agents still hold would be gone from it with no one having asked.
    pub(super) fn saved_agent_for(&self, id: PaneId, cx: &gpui_kit::App) -> Option<SavedAgent> {
        self.saved_agent_held_in(id, cx)
    }

    /// What agent is in pane `id`, as far as the pane itself holds it: its Thread, its screen's agent and session. Also for a pane that went with a server that was replaced
    /// (`carry_on_lost`), which still holds what was in it. None for a pane whose program ended.
    fn saved_agent_held_in(&self, id: PaneId, cx: &gpui_kit::App) -> Option<SavedAgent> {
        let pane = self.panes.get(&id)?;
        let terminal = pane.terminal.read(cx);
        if terminal.exited.is_some() {
            return None;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();

        // 1. A chat pane (`cursio acp`):
        if let Some(chat) = terminal.chat() {
            // A page that has no Thread of an agent under it (the cold page of a new tab, the page of a split of a Terminal) holds the window's own empty Thread over a plain shell: no agent
            // ran, and a record with the name and the line of one would be brought back as an agent that is not installed. It is kept as the page it is (`SavedAgent::is_bare_page`).
            if chat.agentless {
                return Some(record_of_agentless(pane.page, pane.cold_page, now));
            }
            if chat.over && !chat.ready {
                // A Thread that a restart could not bring back stands as its card, and its record is kept, so that the next layout still says what was here until the
                // person answers the card (`WhatToDo::MissingSession`, `MissingCommand`).
                if let Some(kept) = self.pending_carry_on.get(&id) {
                    return Some(kept.clone());
                }
                // A Thread whose program went without a word (its folder is gone, its start did not happen) is kept as the Thread it was, by the line that began it: the pane is
                // all that is left of it, and a window that comes back to the pane finds a shell with the program's last lines, where the Thread and its band that names the
                // reason stood (`Terminal::ended_before_it_spoke`). Any other Thread that did not open is not saved.
                if terminal.program_spoke() || terminal.initial_command().is_none() {
                    return None;
                }
            }
            let who = tabs::non_empty(Some(chat.who.as_str()))
                .or_else(|| terminal.agent_name())
                .unwrap_or(tr!("Agent"))
                .to_string();
            let product = Product::named(&who);
            let session = chat
                .session
                .clone()
                .or_else(|| terminal.session().map(str::to_string))
                .filter(|s| crate::sessions::valid_session_id(s));
            let command = terminal
                .record_line()
                .map(|cmd| cmd.trim_end_matches(['\r', '\n']).to_string());
            return Some(SavedAgent {
                product,
                agent: product.map(|p| p.name().to_string()).unwrap_or(who),
                command,
                session,
                chat: true,
                seen_at: now,
                // What a Thread that went on with another agent begins with is the window's own note, which the new session does not hold.
                seam: chat.items.memo(crate::chat::filed_rows::SEAM, crate::chat_ui::carried::seam_of),
                // What a Thread that came back from the agent's own screen is to be asked for once its agent is up.
                picks: thread_picks(pane, terminal),
                worn: terminal.worn().map(str::to_string),
                // The page that nobody answered is saved as the page it is, so that it comes back as one (`start_tab`).
                page: pane.page,
                // A turn that runs is cut by a restart, and so is one that the offer to go on still stands for (a restart cut it, and nobody has answered): the Thread that
                // comes back says so (`chat_ui::continue_where`).
                in_turn: chat.working.is_some() || terminal.continue_offer || terminal.interrupted_return(),
                spoken: thread_spoken(chat),
                ..SavedAgent::default()
            });
        }

        // 1b. A Thread that a restart is bringing back and that has not spoken yet is saved by the record it was made from, with the session, the turn that was cut and the page that it had:
        // until its program begins the pane looks like any screen with an agent in it, and saved as one it comes back from a second cut as a plain shell (a custom agent) or as the
        // agent's own screen.
        if let Some(record) = terminal.starting_record() {
            return Some(record.clone());
        }

        // 2. A screen agent (TUI on its own screen, or reported by hooks / TSP):
        let status_agent = terminal
            .status
            .as_ref()
            .and_then(|s| tabs::non_empty(s.agent.as_deref()))
            .or_else(|| tabs::non_empty(terminal.agent_name()));
        let process = terminal
            .process
            .as_deref()
            .and_then(|p| tabs::non_empty(Some(p)))
            .filter(|p| !is_shell(p));
        let tsp_active = terminal.is_tsp_active();
        let process_is_agent = process.is_some_and(|p| self.is_agent(p) || Product::named(p).is_some());
        if status_agent.is_none() && !process_is_agent && !tsp_active {
            if let Some(held) = pane.switching.as_ref() {
                let who = tabs::non_empty(Some(held.agent.as_str()))
                    .or_else(|| terminal.agent_name())
                    .unwrap_or(tr!("Agent"));
                let product = Product::named(who);
                let agent = product
                    .map(|p| p.name().to_string())
                    .unwrap_or_else(|| who.to_string());
                let session = held
                    .back
                    .as_ref()
                    .and_then(|back| back.session.clone())
                    .or_else(|| terminal.session().map(str::to_string))
                    .filter(|s| crate::sessions::valid_session_id(s));
                let command = terminal
                    .initial_command()
                    .map(|cmd| cmd.trim_end_matches(['\r', '\n']).to_string())
                    .or_else(|| held.back.as_ref().map(|back| back.command.clone()));
                // A screen that is on its way keeps what its Thread had picked and the moment it began, as a screen that is up does; a Thread that is on its way keeps what it is
                // to be asked for, as one whose agent is not up yet does.
                let screen = held.to == Form::Terminal;
                return Some(SavedAgent {
                    product,
                    agent,
                    command,
                    session,
                    chat: !screen,
                    seen_at: now,
                    seam: None,
                    began_at: screen.then(|| began_secs(terminal)).flatten(),
                    picks: if screen { saved_picks(terminal) } else { thread_picks(pane, terminal) },
                    worn: terminal.worn().map(str::to_string),
                    page: false,
                    cold: false,
                    in_turn: false,
                    spoken: true,
                });
            }
            if let Some(kept) = self.pending_carry_on.get(&id) {
                return Some(kept.clone());
            }
            return None;
        }
        let product = status_agent
            .and_then(Product::named)
            .or_else(|| process.and_then(Product::named))
            .or_else(|| tsp_active.then_some(Product::Omp));
        let agent = product
            .map(|p| p.name().to_string())
            .or_else(|| status_agent.map(str::to_string))
            .or_else(|| process.map(|p| self.program_name(p)))
            .unwrap_or_else(|| tr!("Agent").to_string());
        let session = terminal
            .session()
            .map(str::to_string)
            .filter(|s| crate::sessions::valid_session_id(s))
            // An agent that reports no session but was started by hand with one in its line (`opencode --session ID`) is told by that line, and never found by a guess.
            .or_else(|| product.and_then(|product| self.session_typed_by_hand(id, product, terminal)));
        let command = terminal
            .record_line()
            .map(|cmd| cmd.trim_end_matches(['\r', '\n']).to_string())
            // An agent that the person started by hand has no start line of the window's: what its card names of the words it was typed with comes back with it.
            .or_else(|| product.and_then(|product| self.line_typed_by_hand(id, product, terminal)));
        // The screen says when its program began and keeps what the Thread that it came from had picked (`Terminal::carries_picks`), so that a window that is closed and opened again
        // reads what the person did on the screen from where it began, and the Thread that comes back is asked for the picks (`restore_held`).
        Some(SavedAgent {
            product,
            agent,
            command,
            session,
            chat: false,
            seen_at: now,
            seam: None,
            began_at: began_secs(terminal),
            picks: saved_picks(terminal),
            worn: terminal.worn().map(str::to_string),
            page: false,
            cold: false,
            in_turn: false,
            spoken: true,
        })
    }

    /// Saves the agents of all leaves in `tab` for `TabState.agents`.
    pub(super) fn tab_saved_agents(&self, tab: &Tab, cx: &gpui_kit::App) -> BTreeMap<u32, SavedAgent> {
        let mut agents = BTreeMap::new();
        for id in self.float.panes(tab) {
            if let Some(saved) = self.saved_agent_for(id, cx) {
                agents.insert(id, saved);
            }
        }
        agents
    }

    /// Checks whether a binary is installed on `PATH` or in `self.found`, as a timer asks it (the look at a screen that sleeps, about once a second): from what the window last heard of its
    /// programs (`agents::kept_find`), never from the folders, which a share that is gone would hold for half a minute. A program that the folders have not said anything of yet is not
    /// missing: it is `NotKnownYet`, and nobody takes that for "not installed".
    pub(super) fn binary_available(&self, binary: &str) -> bool {
        if binary.is_empty() {
            return false;
        }
        if self.found.contains(binary) {
            return true;
        }
        !agents::kept_find(binary).is_missing()
    }

    /// `binary_available` for the layout that is put back and the agents that were in it, which is judged for good: a program that nobody has asked about is asked for now, and waited for for a moment
    /// at the most, once (`kept_programs::kept_find_or_first`), so that the first look is not "not yet" where the folders are well.
    pub(super) fn binary_available_for_good(&self, binary: &str) -> bool {
        if binary.is_empty() {
            return false;
        }
        if self.found.contains(binary) {
            return true;
        }
        !agents::kept_programs::kept_find_or_first(binary).is_missing()
    }

    /// Applies `carry_on` decisions to the panes that were restored across tabs when the session server is new (`!same_server`).
    pub(super) fn apply_carry_on_after_restore(&mut self, cx: &mut Context<Self>) {
        if self.pending_carry_on.is_empty() || !self.config.resume_agents() || self.machine.is_some() {
            return;
        }
        self.start_pending_carry_on_stagger(cx);
    }

    /// Starts the stagger schedule for panes in `self.pending_carry_on` that were spawned with a resume command.
    fn start_pending_carry_on_stagger(&mut self, cx: &mut Context<Self>) {
        let mut tab_panes: Vec<(Option<PaneId>, Vec<PaneId>)> = Vec::with_capacity(self.tabs.len());
        for tab in &self.tabs {
            let resuming: Vec<PaneId> = self
                .float
                .panes(tab)
                .into_iter()
                .filter(|id| {
                    self.panes
                        .get(id)
                        .is_some_and(|p| p.terminal.read(cx).initial_command().is_some())
                })
                .collect();
            tab_panes.push((Some(tab.focused), resuming));
        }
        let cores = std::thread::available_parallelism()
            .map(usize::from)
            .unwrap_or(4);
        let schedule = plan_stagger(self.active, &tab_panes, cores);
        for (pane_id, delay) in schedule {
            let Some(saved) = self.pending_carry_on.remove(&pane_id) else {
                continue;
            };
            let label = saved
                .product
                .map(|p| p.name().to_string())
                .unwrap_or_else(|| saved.agent.clone());
            let session = saved.session.clone();
            let hold = !delay.is_zero();
            // A Thread is saved by the record it is made from until it says it is up (`Terminal::starting_record`): the pane that is starting it is not yet more than a screen with an agent in
            // it, and a layout that was written in these seconds and read by a restart would have no Thread in it.
            let thread_record = saved.chat.then(|| saved.clone());
            if let Some(pane) = self.panes.get(&pane_id) {
                pane.terminal.update(cx, |terminal, cx| {
                    if let Some(record) = thread_record {
                        terminal.keep_record_until_up(record);
                    }
                    // A Thread that begins a session of its own (`WhatToDo::Fresh`) is not going back to one, so it has no session to be told is gone:
                    // only a pane whose command names the session is.
                    if let Some(ref s) = session
                        && terminal.initial_command().is_some_and(|line| line.contains(s.as_str()))
                    {
                        terminal.set_carry_on_pending(label.clone(), s.clone());
                    }
                    terminal.mark_resuming(&label, session, hold, cx);
                });
                if hold {
                    let terminal = pane.terminal.downgrade();
                    cx.spawn(async move |_, cx| {
                        cx.background_executor().timer(delay).await;
                        let _ = terminal.update(cx, |terminal, cx| {
                            terminal.release_stagger(cx);
                        });
                    })
                    .detach();
                }
            }
        }
        cx.notify();
    }

    /// How the person said the agent of `saved` comes back after a restart (`[agent_start.KEY] resume`): `safe` for an agent that no card describes, whose flags nothing can tell.
    pub(super) fn resume_rule_for(&self, saved: &SavedAgent) -> Rule {
        saved.product.or_else(|| Product::named(&saved.agent)).map_or_else(Rule::default, |product| self.config.resume_rule_of(product.id()))
    }

    /// The pane `id` has just taken an agent back with words left out of its line (`left_out_note`): the pane keeps the whole line that the agent was started with, so that the layout
    /// that is written next still has it (`Terminal::keep_record_line`), and says what was left out: one quiet line on a screen, and a plain note in a Thread, which is made a moment
    /// after its pane (`thread_at_once`) and so is looked for after it.
    pub(super) fn came_back_without(&mut self, id: PaneId, note: String, whole_line: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(line) = whole_line
            && let Some(pane) = self.panes.get(&id)
        {
            pane.terminal.update(cx, |terminal, _| terminal.keep_record_line(line));
        }
        cx.defer_in(window, move |this, _, cx| {
            let Some(pane) = this.panes.get(&id) else {
                return;
            };
            pane.terminal.update(cx, |terminal, cx| {
                if terminal.chat().is_some() {
                    terminal.note_plainly(&note, cx);
                } else {
                    terminal.note_quiet_line(&note, cx);
                }
            });
        });
    }

    /// Palette command `Command::ResumeLastSessionAgents`: resumes the agents of the last session on demand when
    /// `resume_agents` was `false` at startup.
    pub(super) fn resume_last_session_agents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending_carry_on.is_empty() {
            if let Some(id) = self.tabs.get(self.active).map(|tab| tab.focused) {
                self.say(id, tr!("No saved agents from the last session to resume").to_string(), false, cx);
            }
            return;
        }
        // A Computer's agents are judged by the programs that Computer has, which only it can say: it is asked first (`resume_there`), never judged by this Mac.
        if self.machine.is_some() {
            self.ask_then_resume_there(window, cx);
            return;
        }
        let entries = self.take_pending_in_tab_order();

        let mut new_pending: HashMap<PaneId, SavedAgent> = HashMap::new();
        for (old_pane_id, saved) in entries {
            // A pane that never said its folder gets its agent back all the same, where its shell began (as `restore` does where the setting is on): the record is the person's, and a folder
            // that is not known is no reason to lose it.
            let Some(cwd) = self.panes.get(&old_pane_id).map(|p| p.terminal.read(cx).cwd.clone()) else {
                continue;
            };
            let action = decide_with_rows_under(
                &saved,
                self.resume_rule_for(&saved),
                |bin| self.binary_available_for_good(bin),
                |product, session| session_exists_for(&saved, cwd.as_deref(), product, session),
                pointer_waits_in_kept_rows,
            );
            if let Some((pane, kept, _)) = self.carry_on_action(old_pane_id, saved, action, cwd, window, cx) {
                new_pending.insert(pane, kept);
            }
        }
        self.pending_carry_on.extend(new_pending);
        self.start_pending_carry_on_stagger(cx);
        self.touch(cx);
    }

    /// The records of `pending_carry_on` that belong to a pane of a tab, taken out of it, in the order of the tabs.
    fn take_pending_in_tab_order(&mut self) -> Vec<(PaneId, SavedAgent)> {
        self.tabs
            .iter()
            .flat_map(|tab| self.float.panes(tab))
            .filter_map(|id| {
                let saved = self.pending_carry_on.remove(&id)?;
                Some((id, saved))
            })
            .collect()
    }

    /// What `action` says for the pane `old_pane_id`, done: the agent is started again in a pane that takes its place, or the pane is left a shell with its one line (or a Thread
    /// with its card). Gives the record that stays pending and under which pane (a started agent's is dropped by the stagger when it begins, a Thread's card keeps its own), and the
    /// agent's name when one was started; none when the pane is gone. `cwd` is the folder the pane's shell was in; a pane that does not know it starts the agent where it began, as a pane of
    /// a layout with no folder does.
    fn carry_on_action(
        &mut self,
        old_pane_id: PaneId,
        saved: SavedAgent,
        action: WhatToDo,
        cwd: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(PaneId, SavedAgent, Option<String>)> {
        let chat = saved.chat;
        let mut action = action;
        self.restore_thread_tools(&mut action, &saved, cwd.as_deref());
        let (new_id, kept, label) = match &action {
            WhatToDo::Screen { command, session, label } | WhatToDo::Chat { command, session, label } | WhatToDo::Fresh { command, session, label } => {
                let new_id = self.replace_pane(old_pane_id, format!("{command}\r"), cwd, Some(session.clone()), window, cx)?;
                // A Thread that was in a turn when the restart cut it offers to go on, as it does where the carry-on is at the start (`restore`).
                if matches!(action, WhatToDo::Chat { .. })
                    && saved.in_turn
                    && let Some(pane) = self.panes.get(&new_id)
                {
                    pane.terminal.update(cx, |terminal, _| {
                        terminal.continue_offer = true;
                        terminal.restart_cut = true;
                    });
                }
                (new_id, saved, label.clone())
            }
            WhatToDo::Blank { command, label } => {
                let new_id = self.replace_pane(old_pane_id, format!("{command}\r"), cwd, None, window, cx)?;
                (new_id, begun_anew_record(&saved), label.clone())
            }
            WhatToDo::GuessOnly { .. } | WhatToDo::MissingCommand { .. } | WhatToDo::MissingSession { .. } => {
                let unstarted = unstarted_of(&saved, &action)?;
                let folder = cwd.as_deref().map(|cwd| cwd.to_string_lossy().into_owned()).unwrap_or_default();
                if let Some(pane) = self.panes.get(&old_pane_id) {
                    pane.terminal.update(cx, |terminal, cx| leave_in_pane(terminal, &unstarted, &folder, cx));
                }
                // A Thread that stands as its card keeps its record, as it does at the start of the window.
                return matches!(unstarted, Unstarted::Card { .. }).then_some((old_pane_id, saved, None));
            }
        };
        // What a person had half typed in the Thread's field was put under the number of the pane that `restore` made again, which is the pane that has just been let go of: it goes
        // on with the Thread (`ChatView::carry_draft`, as a switch of form does).
        if chat {
            crate::chat_ui::ChatView::carry_draft(self.machine.as_deref().unwrap_or(""), old_pane_id, new_id);
        }
        // What the agent's rule left out of its line is said in the pane that brings it back.
        if let Some(note) = left_out_note(&left_out_of(&kept, self.resume_rule_for(&kept))) {
            self.came_back_without(new_id, note, kept.command.clone(), window, cx);
        }
        Some((new_id, kept, Some(label)))
    }

    /// A Computer's window, just after `restore` made its panes again because its server is new: the Computer is asked which programs it has, and the agents that were in its
    /// panes come back once it has said (`resume_there`). A window that is not a Computer's, one with no record of an agent to bring back, and one that is not to carry agents on
    /// by itself (`resume_agents` off: the palette's `Resume agents of the last session` is the way then) ask nothing.
    pub(super) fn carry_on_there(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_none() || self.pending_carry_on.is_empty() || !self.config.resume_agents() {
            return;
        }
        self.ask_then_resume_there(window, cx);
    }

    /// Asks the Computer of the window which of the programs of its chat list it has (the question that a start there is judged by, `start_choice`), off the window's own thread, and
    /// brings its agents back when it has answered.
    fn ask_then_resume_there(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(far) = self.far.clone() else {
            return;
        };
        cx.spawn_in(window, async move |this, cx| {
            let told = cx.background_executor().spawn(async move { far.ask(crate::far::Question::Askers) }).await;
            let there: Option<HashSet<String>> = told.ok().and_then(|told| told.found).map(|found| found.into_iter().collect());
            let _ = this.update_in(cx, |this, window, cx| this.resume_there(there.as_ref(), window, cx));
        })
        .detach();
    }

    /// The sessions that agents are in right now on the Computer of this window: those of the panes that the server was already running when the window met it (another
    /// window's, or an earlier start of this one), and those of the panes of this window that are in one (said by the agent, by its Thread, or started back to it a moment ago).
    /// A pane whose record still waits is not one of them: the session it holds is the one that is to be gone back to. Where the Computer's server was replaced under the window, the
    /// list that the window met the server with is the old server's and is not asked (`server_replaced`): the panes that the new one runs are the window's own by now, each told as it appeared.
    fn sessions_up_there(&self, cx: &gpui_kit::App) -> HashSet<String> {
        let of_the_server = self
            .session
            .panes()
            .iter()
            .filter(|_| !self.server_replaced)
            .filter(|info| info.exited.is_none())
            .filter_map(|info| info.status.as_ref()?.session.clone());
        let of_the_window = self.panes.iter().filter(|(id, _)| !self.pending_carry_on.contains_key(*id)).filter_map(|(_, pane)| {
            let terminal = pane.terminal.read(cx);
            if terminal.exited.is_some() {
                return None;
            }
            terminal.session().map(str::to_string)
        });
        of_the_server.chain(of_the_window).collect()
    }

    /// The agents that were in the panes of a Computer's window when its server went down, brought back in those panes (the records that `restore` kept). `there` is what the
    /// Computer says it has. Each agent is judged as a restart of this Mac judges it (`decide`) but by the Computer's programs and never by this Mac's: a program that is here and
    /// not there is not found, and one that is there and not here is. Only what has a line of its own card that goes back to a session is started, and never a session begun anew
    /// (`decide`, and not `decide_with_rows`): a pane whose agent never said its session, or whose program is not on the Computer, stays a shell with its one line. The Computer's
    /// disk cannot be read from here, so a session that is gone is told by the agent's own refusal (`Terminal::set_carry_on_pending`). An agent that is up in a pane of the
    /// Computer already (another window's, or one that was started a moment ago) is never started a second time, and a pane that has a program of the person's in front of it is
    /// left alone, as is one whose folder is not known (its record waits). A Computer that has said nothing (it does not answer, or its Cursio is older and does not know the question) is not guessed about:
    /// its records stay for `Resume agents of the last session`, which asks again. One quiet line says what was resumed.
    pub(super) fn resume_there(&mut self, there: Option<&HashSet<String>>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(there) = there else {
            return;
        };
        let mut up = self.sessions_up_there(cx);
        let mut new_pending: HashMap<PaneId, SavedAgent> = HashMap::new();
        let mut resumed: Vec<String> = Vec::new();
        for (old_pane_id, saved) in self.take_pending_in_tab_order() {
            let Some((cwd, free)) = self.panes.get(&old_pane_id).map(|pane| {
                let terminal = pane.terminal.read(cx);
                (terminal.cwd.clone(), terminal.resume_refusal().is_none())
            }) else {
                continue;
            };
            if !free || saved.page {
                continue;
            }
            // A pane whose folder is not known is not started on a guess (the Computer's disk cannot be read from here), and its record is not lost: it waits for the next `Resume agents of the
            // last session`.
            let Some(cwd) = cwd else {
                new_pending.insert(old_pane_id, saved);
                continue;
            };
            // An agent that no card describes (one the person added by hand) names an adapter by a path of its own, which `decide` would look for on this Mac's disk: it is left as it was.
            if saved.product.or_else(|| Product::named(&saved.agent)).is_none() {
                continue;
            }
            if saved.session.as_deref().is_some_and(|session| up.contains(session.trim())) {
                continue;
            }
            let action = decide_under(&saved, self.resume_rule_for(&saved), |binary| there.contains(binary), |_, _| true);
            if let WhatToDo::Screen { session, .. } | WhatToDo::Chat { session, .. } = &action {
                up.insert(session.clone());
            }
            if let Some((pane, kept, started)) = self.carry_on_action(old_pane_id, saved, action, Some(cwd), window, cx) {
                new_pending.insert(pane, kept);
                resumed.extend(started);
            }
        }
        self.pending_carry_on.extend(new_pending);
        self.start_pending_carry_on_stagger(cx);
        if !resumed.is_empty() {
            let mut names: Vec<&str> = Vec::new();
            for name in &resumed {
                if !names.contains(&name.as_str()) {
                    names.push(name);
                }
            }
            let computer = self.machine.clone().unwrap_or_default();
            self.say_here(tr_f!("Resumed {agents} on {computer}", agents = crate::firstrun::and_list(&names), computer = computer), false, cx);
        }
        self.touch(cx);
    }

    /// The link to a Computer is up again. If the server that answers is another one (the Computer restarted, or its session server was ended and another began), the panes of this window are
    /// gone with the old one, and each hears of it (`Terminal::lost`) a moment after the window hears of the link: they are looked at after that moment (`LOST_SETTLE`, `carry_on_lost`).
    pub(super) fn carry_on_lost_soon(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_none() {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(LOST_SETTLE).await;
            let _ = this.update_in(cx, |this, window, cx| this.carry_on_lost(window, cx));
        })
        .detach();
    }

    /// A Computer whose session server was replaced while its window stayed open: every pane of the window went with the server that held it, and no program of theirs is running. Each is made again
    /// where it stood, as a shell in the folder it was last in and with the screen it had (`remake_lost_pane`), and the agents that were in them come back by themselves, as they do in a window that is
    /// opened after the Computer restarted (`carry_on_there`): no click on `Resume thread` and no line typed. What decides it is the same: the programs that the Computer says it has, and never a second
    /// copy of an agent that is up there already. A pane that no tab holds, the Browser, and a pane that is not gone are left as they are.
    pub(super) fn carry_on_lost(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_none() {
            return;
        }
        let lost: Vec<PaneId> = self
            .tabs
            .iter()
            .flat_map(|tab| self.float.panes(tab))
            .filter(|id| self.panes.get(id).is_some_and(|pane| pane.browser.is_none() && pane.terminal.read(cx).lost))
            .collect();
        if lost.is_empty() {
            return;
        }
        self.server_replaced = true;
        let gone = lost.clone();
        // The Computer's news is nobody's asking: a person who is typing in the palette or in the filter of a panel keeps the keyboard there.
        self.close_unasked(&gone, window, cx, |this, window, cx| {
            let mut made: Vec<(u32, PaneId)> = Vec::new();
            for id in lost {
                // What was in a pane is read before the pane is let go of; a record that still waited for its turn (`pending_carry_on`) is the one the pane holds.
                let record = this.pending_carry_on.remove(&id).or_else(|| this.saved_agent_held_in(id, cx));
                let Some(new) = this.remake_lost_pane(id, window, cx) else {
                    continue;
                };
                if let Some(record) = record {
                    this.pending_carry_on.insert(new, record);
                }
                made.push((id, new));
            }
            // The words that Threads left in their fields are kept under the number their panes had, and the server that is there now numbers its panes again (`restore` does the same for a layout).
            ChatView::carry_drafts_of_a_restart(this.machine.as_deref().unwrap_or(""), &made);
            // A helper stands under its Manager's new pane, as a layout that is opened again puts it: the links of the window were made for the old numbers, which the new server has none of.
            for &(old, new) in &made {
                let parent = rail::parent_of(&(this.machine.clone(), old)).and_then(|(_, parent)| made.iter().find(|(was, _)| *was == parent).map(|(_, now)| *now));
                rail::set_parent(&(this.machine.clone(), old), None);
                if let Some(parent) = parent.filter(|parent| *parent != new) {
                    this.session.restore_parent(new, parent);
                    rail::set_parent(&(this.machine.clone(), new), Some((this.machine.clone(), parent)));
                }
            }
            this.close_peek(window, cx);
            this.focus_current(window, cx);
        });
        self.touch(cx);
        cx.notify();
        self.carry_on_there(window, cx);
    }

    /// A pane that went with a server that was replaced, made again as a shell in the place it had: the same tab, room and neighbours, the keyboard where it was, its name, its mark and its project, in the
    /// folder it was last in. It shows the screen that the old one had, as the pane of a window that is opened again does (`Terminal::revive`), and the old pane is let go of. None where no tab holds the pane.
    /// Nothing is told to the server of the pane that went: its number is another pane's there (`Session::replace_pane` is said to nobody, for a pane that is gone).
    fn remake_lost_pane(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) -> Option<PaneId> {
        let ix = self.tabs.iter().position(|tab| self.float.holds(tab, id))?;
        let (mark, project, given_name, dims, cwd) = {
            let pane = self.panes.get(&id)?;
            let terminal = pane.terminal.read(cx);
            (pane.mark, pane.project.clone(), pane.given_name.clone(), terminal.dimensions(), terminal.cwd.clone())
        };
        super::panes::forget_pane_hud(&self.hud_key(id));
        self.idle_pane_gone(id);
        // The Thread that goes may have asked its agent to be signed in: the window remembers it, as it does for a tab that is closed (`sign_in_memory.rs`).
        self.look_for_sign_in(id, cx);
        // The words that the prompt bar of the old pane had not written yet are written before its view goes (`keep_prompt_words_of`); the bar of the new pane finds them by `Terminal::revive`.
        self.keep_prompt_words_of(id, cx);
        if let Some(old_pane) = self.panes.remove(&id)
            && let Some(chat) = &old_pane.chat
        {
            chat.read(cx).draft_save_now(cx);
        }
        let new = self.spawn_pane(cwd, None, window, cx);
        if let Some(made) = self.panes.get_mut(&new) {
            made.mark = mark;
            made.given_name = given_name;
            made.project = project;
            made.terminal.update(cx, |terminal, _| {
                terminal.copy_dimensions(dims);
                terminal.revive = Some(id);
            });
        }
        self.session.replace_pane(id, new);
        let tab = &mut self.tabs[ix];
        tab.root.replace(id, new);
        self.float.replace(tab.id, id, new);
        if tab.focused == id {
            tab.focused = new;
        }
        if tab.zoomed == Some(id) {
            tab.zoomed = Some(new);
        }
        self.card_moved(id, new);
        self.isolation_moved(id, new);
        Some(new)
    }
}

/// The record of a Thread that has no agent in it: no name, no program and no line, since none ran, so that no word stands in the place of an agent (a record with the name `Agent` was
/// brought back as an agent of that name that is not installed). Under a page that nobody answered (`page`) it is the record of that page, cold where the page was (`SavedAgent::is_bare_page`);
/// without one it is the Thread itself (`SavedAgent::is_agentless_thread`).
pub(super) fn record_of_agentless(page: bool, cold: bool, now: u64) -> SavedAgent {
    SavedAgent { chat: true, page, cold: page && cold, seen_at: now, ..SavedAgent::default() }
}

#[cfg(test)]
mod agentless_tests;

#[cfg(test)]
mod hostile_tests;

#[cfg(test)]
mod unspoken_tests;

#[cfg(test)]
mod rule_tests;

// The test makes a line out of a path, which is one plain word of a line only where a path has no backslashes.
#[cfg(all(test, unix))]
mod stuck_adapter_tests;

#[cfg(all(test, feature = "offscreen"))]
mod computer_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn failed_views_are_scoped_to_the_binding_and_keep_unsent_work(cx: &mut gpui_kit::TestAppContext) {
        use crate::chat::Event;
        use crate::testkit::assistants::of_project;
        use crate::workspace::assistants_tests::{project_folder, scene, tie, with};

        let (opened, store) = scene(cx, "failed-bot-views", &[(77261, "one"), (77262, "two"), (77263, "three")]);
        let (_guard, handle, ws, _clock) = opened;
        let folder = project_folder("failed-bot-views");
        let owner = store.create(of_project("Jun", &folder.to_string_lossy())).unwrap();
        tie(&store, &owner, &folder, "claude", "old-thread");
        with(cx, handle, &ws, |ws, window, cx| {
            for (id, session) in [(77261, "old-thread"), (77262, "old-thread"), (77263, "other-thread")] {
                ws.panes[&id].terminal.update(cx, |terminal, cx| {
                    terminal.cwd = Some(folder.clone());
                    terminal.hears(&[Event::Reset, Event::Hello {
                        who: "Claude Code".into(), cwd: folder.to_string_lossy().into_owned(), ready: false, session: Some(session.into()),
                    }, Event::Note { text: crate::acp::ASSISTANT_RESUME_UNAVAILABLE.into(), bad: true }, Event::Over], cx);
                });
                ws.chat_changed(id, window, cx);
            }
            assert_eq!(ws.failed_restore_views(77261, "old-thread", cx), [77262]);
            let chat = ws.panes[&77262].chat.clone().unwrap();
            chat.update(cx, |chat, cx| chat.add_text("keep this draft", window, cx));
            assert!(ws.failed_restore_views(77261, "old-thread", cx).is_empty());
        });
    }

    fn saved_agent(
        product: Option<Product>,
        agent: &str,
        session: Option<&str>,
        chat: bool,
        command: Option<&str>,
    ) -> SavedAgent {
        SavedAgent {
            product,
            agent: agent.to_string(),
            command: command.map(str::to_string),
            session: session.map(str::to_string),
            chat,
            seen_at: 1_760_000_000,
            seam: None,
            ..SavedAgent::default()
        }
    }

    #[test]
    fn resuming_a_thread_in_place_is_its_own_command_going_back_to_its_session_before_the_agents_words() {
        let started = "\"$CURSIO_BIN\" acp --name \"Claude Code\" --tools panes -- npx -y @agentclientprotocol/claude-agent-acp";
        // The command the Thread was started with keeps its words (`--name`, `--tools`) and gains the session: `session/load`.
        assert_eq!(
            resume_in_place_line(Some(started), "Claude Code", Some("sess-1")).as_deref(),
            Some("\"$CURSIO_BIN\" acp --name \"Claude Code\" --tools panes --resume sess-1 -- npx -y @agentclientprotocol/claude-agent-acp"),
        );
        // No session yet (it ended before its first turn): a new, empty Thread of the same agent, with the same command.
        assert_eq!(resume_in_place_line(Some(started), "Claude Code", None).as_deref(), Some(started));
        assert_eq!(resume_in_place_line(Some(started), "Claude Code", Some("  ")).as_deref(), Some(started));
        // An id that is not one that can be typed is not typed.
        assert_eq!(resume_in_place_line(Some(started), "Claude Code", Some("a b; rm -rf ~")), None);
        assert_eq!(resume_in_place_line(Some(started), "Claude Code", Some("--help")), None);
        // A pane that has no command of its own (it was reattached) starts the agent as a carried-on pane does.
        assert_eq!(
            resume_in_place_line(None, "Claude Code", Some("sess-1")),
            Product::Claude.chat(Some("sess-1")),
        );
        assert_eq!(resume_in_place_line(None, "omp", None), Product::Omp.chat(None));
        // An agent that is not known, with no command of its own, cannot be started again.
        assert_eq!(resume_in_place_line(None, "Mystery", Some("sess-1")), None);
        // A command that is not a Thread's has no `--` to put the session before.
        assert_eq!(resume_in_place_line(Some("claude"), "Claude Code", Some("sess-1")), None);
    }

    #[test]
    fn screen_and_chat_resume_commands_for_every_product() {
        let cases = [
            (
                Product::Claude,
                "sess-claude-1",
                "claude --resume sess-claude-1",
                // fix153 t1: the card pins the version of the adapter (`PACKAGE@VERSION`), so the line it starts with names it.
                "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-claude-1 -- npx -y @agentclientprotocol/claude-agent-acp@0.115.1",
            ),
            (
                Product::Codex,
                "sess-codex-2",
                "codex resume sess-codex-2",
                "\"$CURSIO_BIN\" acp --name \"Codex\" --resume sess-codex-2 -- npx -y @agentclientprotocol/codex-acp@2.13.0",
            ),
            (
                Product::Omp,
                "sess-omp-3",
                "omp --resume sess-omp-3",
                "\"$CURSIO_BIN\" acp --name \"omp\" --resume sess-omp-3 -- omp --mode rpc",
            ),
            (
                Product::Pi,
                "sess-pi-4",
                "pi --session sess-pi-4",
                "\"$CURSIO_BIN\" acp --name \"pi\" --resume sess-pi-4 -- npx -y pi-acp@0.0.35",
            ),
            (
                Product::Cursor,
                "sess-cursor-5",
                "cursor-agent --resume sess-cursor-5",
                "\"$CURSIO_BIN\" acp --name \"Cursor Agent\" --resume sess-cursor-5 -- cursor-agent acp",
            ),
            (
                Product::OpenCode,
                "sess-opencode-6",
                "opencode --session sess-opencode-6",
                "\"$CURSIO_BIN\" acp --name \"OpenCode\" --resume sess-opencode-6 -- opencode acp",
            ),
        ];

        for (product, session, expected_screen, expected_chat) in cases {
            let screen = decide(
                &saved_agent(Some(product), product.name(), Some(session), false, None),
                |_| true,
                |_, _| true,
            );
            assert_eq!(
                screen,
                WhatToDo::Screen {
                    command: expected_screen.to_string(),
                    session: session.to_string(),
                    label: product.name().to_string(),
                },
                "screen resume for {product:?}"
            );

            let chat = decide(
                &saved_agent(Some(product), product.name(), Some(session), true, None),
                |_| true,
                |_, _| true,
            );
            assert_eq!(
                chat,
                WhatToDo::Chat {
                    command: expected_chat.to_string(),
                    session: session.to_string(),
                    label: product.name().to_string(),
                },
                "chat resume for {product:?}"
            );
        }
    }

    #[test]
    fn guess_only_when_session_is_none_for_omp_and_pi() {
        for product in [Product::Omp, Product::Pi] {
            let action = decide(
                &saved_agent(Some(product), product.name(), None, false, None),
                |_| true,
                |_, _| true,
            );
            match action {
                WhatToDo::GuessOnly { label, note } => {
                    assert_eq!(label, product.name());
                    assert!(note.contains("No session ID was reported."), "{note}");
                    assert!(note.contains("\u{2318}\u{21e7}S"), "{note}");
                }
                other => panic!("expected GuessOnly for {product:?}, got {other:?}"),
            }
        }
    }

    #[test]
    fn missing_command_and_missing_session_leave_pane_a_shell_with_quiet_note() {
        let missing_bin = decide(
            &saved_agent(Some(Product::Claude), "Claude Code", Some("sess-1"), false, None),
            |bin| bin != "claude",
            |_, _| true,
        );
        match missing_bin {
            WhatToDo::MissingCommand { label, binary, note } => {
                assert_eq!(label, "Claude Code");
                assert_eq!(binary, "claude");
                assert!(note.contains("`claude` was not found on PATH"), "{note}");
            }
            other => panic!("expected MissingCommand, got {other:?}"),
        }

        let missing_sess = decide(
            &saved_agent(Some(Product::Codex), "Codex", Some("gone-session-99"), true, None),
            |_| true,
            |_, id| id != "gone-session-99",
        );
        match missing_sess {
            WhatToDo::MissingSession { label, session, note } => {
                assert_eq!(label, "Codex");
                assert_eq!(session, "gone-session-99");
                assert!(note.contains("gone-session-99"), "{note}");
                assert!(note.contains("The session gone-session-99 is gone."), "{note}");
            }
            other => panic!("expected MissingSession, got {other:?}"),
        }
    }

    #[test]
    fn stagger_orders_active_tab_first_and_spaces_launches_by_700ms() {
        // Tab 0 has panes [1, 2]; Tab 1 (active, focused = 4) has panes [3, 4]; Tab 2 has pane [5].
        let tabs = vec![
            (Some(1), vec![1, 2]),
            (Some(4), vec![3, 4]),
            (Some(5), vec![5]),
        ];
        let schedule = plan_stagger(1, &tabs, 4);
        assert_eq!(
            schedule,
            vec![
                (4, Duration::from_millis(0)),
                (3, Duration::from_millis(700)),
                (1, Duration::from_millis(1400)),
                (2, Duration::from_millis(2100)),
                (5, Duration::from_millis(2800)),
            ]
        );
        assert_eq!(max_parallel_resumes(0), 1);
        assert_eq!(max_parallel_resumes(8), 8);
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn restoring_state_with_new_server_resumes_screen_and_chat_panes_and_leaves_shells_quiet(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use crate::config::{AxisState, NodeState};
        use crate::workspace::popover_kit;

        let mut agents = BTreeMap::new();
        agents.insert(10, saved_agent(Some(Product::Claude), "Claude Code", Some("sess-screen-1"), false, None));
        agents.insert(11, saved_agent(Some(Product::Codex), "Codex", Some("sess-chat-2"), true, None));
        agents.insert(12, saved_agent(Some(Product::Omp), "omp", None, false, None));

        let state = State {
            server_id: 999_999,
            active: 0,
            tabs: vec![TabState {
                root: NodeState::Split {
                    axis: AxisState::Columns,
                    ratio: 0.5,
                    first: Box::new(NodeState::Split {
                        axis: AxisState::Rows,
                        ratio: 0.5,
                        first: Box::new(NodeState::Leaf { pane: 10, cwd: Some("/tmp".to_string()) }),
                        second: Box::new(NodeState::Leaf { pane: 11, cwd: Some("/tmp".to_string()) }),
                    }),
                    second: Box::new(NodeState::Split {
                        axis: AxisState::Rows,
                        ratio: 0.5,
                        first: Box::new(NodeState::Leaf { pane: 12, cwd: Some("/tmp".to_string()) }),
                        second: Box::new(NodeState::Leaf { pane: 13, cwd: Some("/tmp".to_string()) }),
                    }),
                },
                focused: 10,
                name: Some("work".to_string()),
                kept_with: None,
                pinned: false,
                zoomed: None,
                marks: BTreeMap::from([(10, "coral".to_string())]),
                managers: vec![10],
                agents,
                floats: Vec::new(),
                panel: None,
            }],
            ..State::default()
        };

        let (_guard, _handle, workspace) = popover_kit::window(cx, move |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let machines = cx.new(|_| Machines::new("here".into(), Vec::new()));
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            let config = Config::default();
            let mut ws = Workspace::new(scheme, config, session, State::default(), None, machines, window, cx);
            ws._scan = None;
            ws._quiet = None;
            ws._news = None;
            ws.files.watch = None;
            ws.projects.watch = None;
            ws.tabs.clear();
            ws.panes.clear();
            ws.found = ["claude", "codex", "omp"].into_iter().map(str::to_string).collect();
            ws.persist = true;
            ws.restore(&state, window, cx);
            ws.save_task = None;
            ws.persist = false;
            ws
        });

        cx.update(|cx| {
            let ws = workspace.read(cx);
            assert_eq!(ws.tabs.len(), 1);
            let leaves = ws.tabs[0].root.leaves();
            assert_eq!(leaves.len(), 4);

            // Leaf 0 (was 10): screen agent (`claude --resume sess-screen-1`), starts first in active tab.
            let t0 = ws.panes[&leaves[0]].terminal.read(cx);
            assert_eq!(t0.initial_command(), Some("claude --resume sess-screen-1\r"));
            assert_eq!(
                t0.status.as_ref().and_then(|s| s.message.as_deref()),
                Some("Resuming")
            );
            assert!(!t0.is_held_for_stagger());

            // Leaf 1 (was 11): chat agent (`cursio acp --name "Codex" --resume sess-chat-2 ...`), held for 700ms stagger.
            let t1 = ws.panes[&leaves[1]].terminal.read(cx);
            assert_eq!(
                t1.initial_command(),
                // Mended to the new fact of fix153 t1: the adapter of Codex is named at the version that was tried (`PACKAGE@VERSION`).
                Some("\"$CURSIO_BIN\" acp --name \"Codex\" --resume sess-chat-2 --tools panes -- npx -y @agentclientprotocol/codex-acp@2.13.0\r")
            );
            assert_eq!(
                t1.status.as_ref().and_then(|s| s.message.as_deref()),
                Some("Resuming")
            );
            assert!(t1.is_held_for_stagger());

            // Leaf 2 (was 12): GuessOnly (`omp` without session id) -> plain shell with quiet selectable line.
            let t2 = ws.panes[&leaves[2]].terminal.read(cx);
            assert_eq!(t2.initial_command(), None);
            // The note says what happened and the one thing to do, and its cause on a line of its own (mended to the new words of `guess_only_note`).
            assert!(t2.screen_text().contains("omp was running here before the restart."), "screen text: {}", t2.screen_text());
            assert!(t2.screen_text().contains("No session ID was reported."), "screen text: {}", t2.screen_text());

            // Leaf 3 (was 13): plain shell -> untouched shell.
            let t3 = ws.panes[&leaves[3]].terminal.read(cx);
            assert_eq!(t3.initial_command(), None);
            assert!(t3.status.is_none());
        });

        // Advance clock by RESUME_STAGGER (700 ms): Leaf 1 is released from stagger.
        cx.executor().advance_clock(RESUME_STAGGER);
        cx.run_until_parked();
        cx.update(|cx| {
            let ws = workspace.read(cx);
            let leaves = ws.tabs[0].root.leaves();
            let t1 = ws.panes[&leaves[1]].terminal.read(cx);
            assert!(!t1.is_held_for_stagger());
            // Marks are carried over onto the restored pane.
            assert!(!ws.panes[&leaves[0]].mark.is_empty());
        });

        // When server_id matches the current session server (`same_server`), carry_on does nothing.
        workspace.update(cx, |ws, cx| {
            let same_state = State {
                server_id: ws.session.server_id(),
                ..State::default()
            };
            ws.pending_carry_on.clear();
            ws.apply_carry_on_after_restore(cx);
            assert_eq!(same_state.server_id, ws.session.server_id());
            assert!(ws.pending_carry_on.is_empty());
        });
    }

    #[cfg(feature = "offscreen")]
    #[gpui_kit::test]
    fn a_pane_that_is_switching_is_saved_with_its_agent(cx: &mut gpui_kit::TestAppContext) {
        use crate::chat;
        use crate::workspace::door_tests::{quiet_workspace, tab_of};
        use crate::workspace::popover_kit;

        let (_guard, handle, workspace) = popover_kit::window(cx, move |window, cx| {
            let mut ws = quiet_workspace(window, cx);
            ws.config.agents.push(crate::config::AgentConfig {
                name: "Claude Code".to_string(),
                command: "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /tmp/standin-claude-acp".to_string(),
            });
            tab_of(&mut ws, &[10], "work", window, cx);
            ws.active = 0;
            ws.panes[&10].terminal.update(cx, |terminal, cx| {
                terminal.hears(
                    &[
                        chat::Event::Reset,
                        chat::Event::Hello {
                            who: "Claude Code".into(),
                            cwd: "/tmp/project".into(),
                            ready: true,
                            session: Some("sess-switch-42".into()),
                        },
                    ],
                    cx,
                );
            });
            ws
        });

        // Switch from Thread to Terminal: the new pane is in flight (`pane.switching.is_some()`) and has no live
        // chat or screen process yet. Saving state right now must record the agent and its session for the target form.
        handle
            .update(cx, |_, window, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.switch_form_with(10, Some(Form::Terminal), false, window, cx);
                });
            })
            .expect("window open");

        cx.update(|cx| {
            let ws = workspace.read(cx);
            let new_pane = ws.tabs[0].focused;
            assert!(ws.panes[&new_pane].switching.is_some(), "pane is in flight");
            let saved = ws.tab_saved_agents(&ws.tabs[0], cx);
            let entry = saved.get(&new_pane).expect("switching pane is saved in agents");
            assert_eq!(entry.product, Some(Product::Claude));
            assert_eq!(entry.agent, "Claude Code");
            assert_eq!(entry.session.as_deref(), Some("sess-switch-42"));
            assert!(!entry.chat, "switching to Terminal records chat = false");
            assert_eq!(entry.command.as_deref(), Some("claude --resume sess-switch-42"));
        });

        // Press the switch again to go back to the Thread while the cover is still up (`switch_back` sets `back = None`):
        // saving state in the middle of the way back still records the Thread agent, session, and command.
        handle
            .update(cx, |_, window, cx| {
                workspace.update(cx, |ws, cx| {
                    let current = ws.tabs[0].focused;
                    let held = ws.panes.get_mut(&current).and_then(|p| p.switching.as_mut()).expect("switching");
                    held.since = Instant::now() - Duration::from_secs(1);
                    ws.switch_form_with(current, Some(Form::Chat), false, window, cx);
                });
            })
            .expect("window open");

        cx.update(|cx| {
            let ws = workspace.read(cx);
            let back_pane = ws.tabs[0].focused;
            assert!(ws.panes[&back_pane].switching.is_some(), "pane is switching back");
            let saved = ws.tab_saved_agents(&ws.tabs[0], cx);
            let entry = saved.get(&back_pane).expect("switching-back pane is saved in agents");
            assert_eq!(entry.product, Some(Product::Claude));
            assert_eq!(entry.agent, "Claude Code");
            assert_eq!(entry.session.as_deref(), Some("sess-switch-42"));
            assert!(entry.chat, "switching back to Thread records chat = true");
            assert!(
                entry
                    .command
                    .as_deref()
                    .is_some_and(|cmd| cmd.contains("--resume sess-switch-42") && cmd.contains("/tmp/standin-claude-acp")),
                "command: {:?}",
                entry.command
            );
        });
    }

    #[test]
    fn first_command_binary_strips_quotes_and_extracts_basename() {
        let cases: &[(&str, Option<&str>)] = &[
            ("\"/tmp/bin/claude\" --resume s1", Some("claude")),
            ("'/tmp/bin/claude' --resume s1", Some("claude")),
            ("/usr/local/bin/claude --resume s1", Some("claude")),
            ("claude", Some("claude")),
            ("\"/Applications/My Agents/claude-code\" --resume s1", Some("claude-code")),
            ("'/Users/me/My Tools/custom-agent' --acp", Some("custom-agent")),
            ("", None),
            ("   ", None),
            ("\"\"", None),
            ("''", None),
        ];
        for (input, expected) in cases {
            assert_eq!(first_command_binary(input), *expected, "input: {input:?}");
        }

        // Also verify `decide` with a quoted custom path in `saved.command`:
        let saved = saved_agent(
            Some(Product::Claude),
            "Claude Code",
            Some("sess-quoted"),
            false,
            Some("\"/tmp/my tools/claude\" --resume sess-quoted"),
        );
        assert_eq!(
            decide(&saved, |bin| bin == "claude", |_, _| true),
            WhatToDo::Screen {
                command: "claude --resume sess-quoted".to_string(),
                session: "sess-quoted".to_string(),
                label: "Claude Code".to_string(),
            }
        );
    }

    #[test]
    fn no_source_file_says_sessions_panel_has_cmd_shift_s_shortcut() {
        let hint = crate::terminal::open_sessions_hint();
        assert_eq!(hint, "open Sessions in the search (\u{2318}\u{21e7}S) or in the Sessions panel");
        assert!(guess_only_note("omp").contains(&hint));
        assert!(missing_command_note("Claude Code", "claude").contains(&hint));
        assert!(missing_session_note("Claude Code", "sess-1").contains(&hint));

        let forbidden_raw = concat!("Sessions panel (", "\u{2318}\u{21e7}S)");
        let forbidden_escaped = concat!("Sessions panel (", "\\u{2318}\\u{21e7}S)");
        let forbidden_ticked = concat!("Sessions panel (`", "\u{2318}\u{21e7}S`)");
        let mut stack = vec![crate::testkit::tree::root().join("src")];
        while let Some(dir) = stack.pop() {
            let entries = std::fs::read_dir(&dir).expect("read src dir");
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                    let text = std::fs::read_to_string(&path).expect("read rs file");
                    assert!(
                        !text.contains(forbidden_raw)
                            && !text.contains(forbidden_escaped)
                            && !text.contains(forbidden_ticked),
                        "{} still claims the Sessions panel has the ⌘⇧S shortcut",
                        path.display()
                    );
                }
            }
        }
    }

    #[test]
    fn product_adapter_and_custom_acp_after_dash_dash_agree_for_every_product() {
        for &product in Product::all() {
            let (name, adapter) = product.adapter().expect("every Product has an adapter");
            assert_eq!(name, product.name());
            let chat = product.chat(Some("sess-1")).expect("chat command");
            assert_eq!(
                custom_acp_after_dash_dash(&chat),
                None,
                "Product::chat for {product:?} ({chat}) must be recognized as a built-in Product adapter"
            );
            assert_eq!(
                custom_acp_after_dash_dash(&format!("\"$CURSIO_BIN\" acp --name \"{name}\" -- {adapter}")),
                None,
                "Product::adapter for {product:?} ({adapter}) must be recognized as a built-in Product adapter"
            );
        }
        // Gemini CLI and dsh are Products since `fix16_agent_dsh_gemini` (the loop above has them): their adapters are built in. A program
        // that no Product runs is custom.
        assert_eq!(custom_acp_after_dash_dash("\"$CURSIO_BIN\" acp --name \"Gemini CLI\" -- gemini --acp"), None);
        assert_eq!(
            custom_acp_after_dash_dash("\"$CURSIO_BIN\" acp --name \"Goose\" -- goose acp"),
            Some(("goose", "goose acp"))
        );
        assert_eq!(
            custom_acp_after_dash_dash("\"$CURSIO_BIN\" acp -- /opt/custom-agent --stdio"),
            Some(("custom-agent", "/opt/custom-agent --stdio"))
        );
    }

    #[test]
    fn a_thread_started_with_a_custom_command_called_claude_keeps_it_after_a_restart() {
        let table = [
            (
                "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- /path/to/claude",
                Some(("claude", "/path/to/claude")),
            ),
            (
                "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- \"/path/to/claude\" --flag",
                Some(("claude", "\"/path/to/claude\" --flag")),
            ),
            (
                "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- claude --acp",
                Some(("claude", "claude --acp")),
            ),
            (
                "\"$CURSIO_BIN\" acp --name \"Codex\" -- /path/to/codex",
                Some(("codex", "/path/to/codex")),
            ),
            (
                "\"$CURSIO_BIN\" acp --name \"Codex\" -- codex --acp",
                Some(("codex", "codex --acp")),
            ),
            (
                "\"$CURSIO_BIN\" acp --name \"Claude Code\" -- npx -y @agentclientprotocol/claude-agent-acp",
                None,
            ),
            (
                "\"$CURSIO_BIN\" acp --name \"Codex\" -- npx -y @agentclientprotocol/codex-acp",
                None,
            ),
            ("claude --resume sess-1", None),
            ("claude -- some-arg", None),
        ];
        for (cmd, expected) in table {
            assert_eq!(
                custom_acp_after_dash_dash(cmd),
                expected,
                "custom_acp_after_dash_dash for {cmd:?}"
            );
        }

        let custom_claude = saved_agent(
            Some(Product::Claude),
            "Claude Code",
            Some("sess-claude-custom"),
            true,
            Some("\"$CURSIO_BIN\" acp --name \"Claude Code\" -- \"/path/to/claude\""),
        );
        assert_eq!(
            decide(&custom_claude, |bin| bin == "claude", |_, _| true),
            WhatToDo::Chat {
                command: "\"$CURSIO_BIN\" acp --name \"Claude Code\" --resume sess-claude-custom -- \"/path/to/claude\""
                    .to_string(),
                session: "sess-claude-custom".to_string(),
                label: "Claude Code".to_string(),
            }
        );

        let custom_codex = saved_agent(
            Some(Product::Codex),
            "Codex",
            Some("sess-codex-custom"),
            true,
            Some("\"$CURSIO_BIN\" acp --name \"Codex\" -- /path/to/codex --fast"),
        );
        assert_eq!(
            decide(&custom_codex, |bin| bin == "codex", |_, _| true),
            WhatToDo::Chat {
                command: "\"$CURSIO_BIN\" acp --name \"Codex\" --resume sess-codex-custom -- /path/to/codex --fast"
                    .to_string(),
                session: "sess-codex-custom".to_string(),
                label: "Codex".to_string(),
            }
        );
    }

    #[test]
    fn session_exists_on_disk_respects_vendor_home_env_vars_in_throwaway_home() {
        static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        CHECK_DISK_IN_TEST.with(|c| c.set(true));

        let tmp = std::env::temp_dir().join(format!(
            "cursio-carry-on-env-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&tmp).expect("create temp dir");

        let cases = [
            (
                Product::Claude,
                "CLAUDE_CONFIG_DIR",
                "projects/-tmp-proj",
                "sess-claude-ok.jsonl",
                "sess-claude-ok",
            ),
            (
                Product::Codex,
                "CODEX_HOME",
                "sessions/2026/10/18",
                "rollout-2026-10-18T10-00-00-sess-codex-ok.jsonl",
                "sess-codex-ok",
            ),
            (
                Product::Omp,
                "OMP_CODING_AGENT_DIR",
                "sessions/--tmp-proj--",
                "2026-10-18T10-00-00_sess-omp-ok.jsonl",
                "sess-omp-ok",
            ),
        ];

        for (product, var, rel_dir, file_name, existing_id) in cases {
            let vendor_home = tmp.join(product.key());
            std::fs::create_dir_all(&vendor_home).expect("create vendor home");
            let prev = std::env::var_os(var);
            unsafe {
                std::env::set_var(var, &vendor_home);
            }

            // Before any session files exist under the vendor's home, `session_exists_on_disk` returns `true` so
            // launch proceeds.
            assert!(
                session_exists_on_disk(product, "any-session-id"),
                "{product:?} with empty {var} should allow resume"
            );

            // Once a `.jsonl` session file exists under the vendor's session directory, only existing sessions match.
            let sub = vendor_home.join(rel_dir);
            std::fs::create_dir_all(&sub).expect("create session subdir");
            std::fs::write(sub.join(file_name), "{}\n").expect("write session file");

            assert!(
                session_exists_on_disk(product, existing_id),
                "{product:?} should find {existing_id} under {var}"
            );
            assert!(
                !session_exists_on_disk(product, "missing-session-id"),
                "{product:?} should reject missing session when {var} has session files"
            );

            match prev {
                Some(val) => unsafe { std::env::set_var(var, val) },
                None => unsafe { std::env::remove_var(var) },
            }
        }

        CHECK_DISK_IN_TEST.with(|c| c.set(false));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn fork_in_place_line_puts_fork_before_separator_and_keeps_custom_flags() {
        assert_eq!(
            fork_in_place_line(
                Some("\"$CURSIO_BIN\" acp --tools panes --name \"Codex\" -- /opt/codex-acp"),
                "Codex",
                Some("sess-9"),
            ),
            Some("\"$CURSIO_BIN\" acp --tools panes --name \"Codex\" --fork sess-9 -- /opt/codex-acp".into())
        );
        assert_eq!(
            fork_in_place_line(None, "Codex", Some("sess-9")),
            // Mended to the new fact of fix153 t1: the adapter of Codex is named at the version that was tried (`PACKAGE@VERSION`).
            Some("\"$CURSIO_BIN\" acp --name \"Codex\" --fork sess-9 -- npx -y @agentclientprotocol/codex-acp@2.13.0".into())
        );
        assert_eq!(fork_in_place_line(None, "Codex", None), None);
        assert_eq!(fork_in_place_line(None, "Codex", Some("bad id")), None);
    }

    #[test]
    fn a_fork_that_made_no_session_is_asked_for_again_as_the_same_fork_and_never_as_a_new_session() {
        let point = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef:2";
        // The line that the pane keeps has the fork taken out of it (`fresh_chat_command`): the line that it was started with says which session and which message.
        let started = "\"$CURSIO_BIN\" acp --tools panes --name \"Codex\" --fork sess-9 -- /opt/codex-acp\r";
        let kept = crate::agents::fresh_chat_command(started);
        assert_eq!(kept.as_deref(), Some("\"$CURSIO_BIN\" acp --tools panes --name \"Codex\" -- /opt/codex-acp"));
        assert_eq!(
            fork_again_line(kept.as_deref(), Some(started)),
            Some("\"$CURSIO_BIN\" acp --tools panes --name \"Codex\" --fork sess-9 -- /opt/codex-acp".into()),
            "the same fork of the same session, with the words that the Thread kept"
        );
        let at_a_message = format!("\"$CURSIO_BIN\" acp --name \"Codex\" --fork sess-9 --fork-point {point} -- /opt/codex-acp\r");
        let kept = crate::agents::fresh_chat_command(&at_a_message);
        assert_eq!(
            fork_again_line(kept.as_deref(), Some(&at_a_message)),
            Some(format!("\"$CURSIO_BIN\" acp --name \"Codex\" --fork sess-9 --fork-point {point} -- /opt/codex-acp")),
            "a fork at a message is asked again at the same message"
        );
        // A pane that forked nothing has no fork to ask for again, and what cannot be typed is not typed.
        let plain = "\"$CURSIO_BIN\" acp --name \"Codex\" -- /opt/codex-acp\r";
        assert_eq!(fork_again_line(crate::agents::fresh_chat_command(plain).as_deref(), Some(plain)), None);
        assert_eq!(fork_again_line(kept.as_deref(), None), None);
        assert_eq!(fork_again_line(None, Some(started)), None);
        let odd = "\"$CURSIO_BIN\" acp --fork --help -- /opt/codex-acp\r";
        assert_eq!(fork_again_line(Some("\"$CURSIO_BIN\" acp -- /opt/codex-acp"), Some(odd)), None);
        let bad_point = "\"$CURSIO_BIN\" acp --fork sess-9 --fork-point nonsense -- /opt/codex-acp\r";
        assert_eq!(fork_again_line(Some("\"$CURSIO_BIN\" acp -- /opt/codex-acp"), Some(bad_point)), None);
    }
}

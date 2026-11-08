//! A Thread's pick of the effort, for an agent whose own settings force a level (`build196_claude_pick_beats_forced`, e1 and e2; A635, A656).
//!
//! Claude Code reads `CLAUDE_CODE_EFFORT_LEVEL` from the person's settings file, and that level beats the adapter's `session/set_config_option effort`, the `--effort` flag and the process's own
//! environment: a pick in the Thread did nothing, and the footer said so in a sentence that named the variable. What beats the file is the settings of the flag layer
//! (`--settings '{"env":{...}}'`), and claude-agent-acp 0.99.0 reads them from `_meta.claudeCode.options.settings` of `session/new`, `session/load`, `session/resume` and `session/fork`; it
//! rebuilds its program, with the history kept, when a session that is asked for again has other settings (`.par/ref/claude_effort/`). So:
//!  - every request that opens a session or goes back to one carries the level in that `_meta` (`Engine::with_forced_level`, in `session.rs` beside `with_extra_dirs`): the Thread's own pick,
//!    else the level that the file forces (e1);
//!  - a pick of the effort is a request of its own to the session that the Thread has, with the new level in the same `_meta`: `session/resume` where the agent can (it tells nothing again),
//!    else `session/load` with what it tells again not told again (`swallows`). It goes only between two turns: a pick during a turn waits for the turn's end, and what is said while one is on
//!    its way waits for its answer. The chip shows a pick at once and falls back, with the line that says why, when the agent refuses it (e2);
//!  - a pick of `Default` is told as the word that is no level (`unset`): the program is then at the model's own level.
//!
//! The card says which adapter has the door, from which version, and where its settings stand in `_meta` (`vendors::forced_effort::LevelDoor`). An adapter without it, another agent and a
//! folder that is not on this computer get no `_meta`, and a pick goes as it always went.

use super::*;
use crate::vendors::forced_effort::LevelDoor;
use std::collections::VecDeque;

/// How long a pick of the level waits for its answer: the program of the agent is begun again by it, which takes seconds, and an agent that never answers is not waited for for ever.
pub(super) const LEVEL_WITHIN: Duration = Duration::from_secs(60);

/// What the engine keeps for the door.
#[derive(Default)]
pub(super) struct Level {
    /// The card's door, where the adapter said, when it started, that it has it.
    pub(super) door: Option<LevelDoor>,
    /// The key that the level is told by (`CLAUDE_CODE_EFFORT_LEVEL`).
    pub(super) key: &'static str,
    /// The Thread's own pick, in the words of the key (`low`, `unset`): it outranks the level that the file forces at every start of the program.
    pub(super) pick: Option<String>,
    /// The level that the program that runs was started with through the door, in the words of the key: none where nothing forces a level, and a pick is asked as any other.
    pub(super) now: Option<String>,
    /// Picks that wait for the end of the turn or for the one before them, in the order they were made.
    waiting: VecDeque<Pick>,
    /// The request that carries a pick, until the agent answers it.
    flight: Option<Flight>,
}

/// A pick of the effort: the option, the value of the choice that was picked, and what the chip held before it.
struct Pick {
    id: String,
    value: String,
    before: String,
}

/// A pick that was asked of the agent, with what the engine had before it, to go back to where the agent refuses it.
struct Flight {
    call: u64,
    pick: Pick,
    since: Duration,
    /// It is a `session/load`: the agent tells the session again, and none of it is told again.
    reload: bool,
    earlier_pick: Option<String>,
    earlier_now: Option<String>,
}

fn is_effort(setting: &chat::Setting) -> bool {
    setting.category == "thought_level" || setting.id == "thought_level"
}

impl Engine {
    /// The adapter said who it is: whether it has the door that the card names (`LevelDoor::opens_for`). A window is told that it has, and again when one comes later.
    pub(super) fn learn_level_door(&mut self, info: Option<&Value>, out: &mut Vec<Out>) {
        let name = info.and_then(|info| text(info, "name")).unwrap_or_default();
        let version = info.and_then(|info| text(info, "version")).unwrap_or_default();
        let forced = self.vendor().and_then(|card| card.forced_effort);
        self.level.door = forced.and_then(|forced| forced.door).filter(|door| door.opens_for(name, version));
        self.level.key = forced.map_or("", |forced| forced.key);
        if self.level.door.is_some() {
            self.window(out, chat::Event::LevelDoor { open: true });
        }
    }

    /// The words that the key is told for a choice of the adapter's levels: the agent's own choice is no level.
    fn level_word(&self, value: &str) -> String {
        self.level.door.map_or_else(|| value.to_string(), |door| door.word_for(value).to_string())
    }

    /// The choice of the adapter's levels that stands for words that the key was told.
    fn level_choice(&self, word: &str) -> String {
        self.level.door.map_or_else(|| word.to_string(), |door| door.choice_for(word).to_string())
    }

    /// Whether a pick of the option `id` goes through the door: the adapter has it, the program runs with a level that was told through it (the person's settings force one), the agent can
    /// go back to its session, and the option is the effort.
    pub(super) fn level_takes(&self, id: &str) -> bool {
        self.level.door.is_some()
            && self.level.now.is_some()
            && (self.can_resume || self.can_load)
            && self.session.is_some()
            && (self.waking || matches!(self.phase, Phase::Idle | Phase::Turn(_) | Phase::Asleep))
            && self.settings.iter().any(|setting| setting.id == id && is_effort(setting))
    }

    /// A pick of the effort that goes through the door. The chip shows it at once. Where the agent is let go of, the next start of its program is given it (`with_forced_level`), and
    /// otherwise it waits for the end of the turn and for the picks before it, and is asked of the session by itself.
    pub(super) fn level_picked(&mut self, id: &str, value: &str, before: String, out: &mut Vec<Out>) {
        self.set_current(id, value, out);
        if self.phase == Phase::Asleep || self.waking {
            self.level.pick = Some(self.level_word(value));
            return;
        }
        self.level.waiting.push_back(Pick { id: id.to_string(), value: value.to_string(), before });
        self.level_send(out);
    }

    /// Whether a pick is on its way or waits: the Thread is not at rest, and what is said waits behind it.
    pub(super) fn level_busy(&self) -> bool {
        self.level.flight.is_some() || !self.level.waiting.is_empty()
    }

    /// Whether the session is being told again for a pick and the agent tells all of it once more.
    pub(super) fn level_reloads(&self) -> bool {
        self.level.flight.as_ref().is_some_and(|flight| flight.reload)
    }

    /// What `next` asks first: a pick that waited for the end of the turn goes now, and what waits goes behind its answer. Whether a pick is on its way.
    pub(super) fn level_gate(&mut self, out: &mut Vec<Out>) -> bool {
        if self.level.flight.is_none() && !self.level.waiting.is_empty() {
            self.enter(Phase::Idle);
            self.level_send(out);
        }
        self.level.flight.is_some()
    }

    /// The next pick is asked of the session, when the agent is between two turns and no other is on its way.
    fn level_send(&mut self, out: &mut Vec<Out>) {
        if self.level.flight.is_some() || self.level.waiting.is_empty() || self.phase != Phase::Idle || self.waits_for_compaction() || self.keep_waits() {
            return;
        }
        let (Some(door), Some(session)) = (self.level.door, self.session.clone()) else {
            return;
        };
        let Some(pick) = self.level.waiting.pop_front() else {
            return;
        };
        let reload = !self.can_resume;
        let method = if reload { "session/load" } else { "session/resume" };
        let (earlier_pick, earlier_now) = (self.level.pick.clone(), self.level.now.clone());
        self.level.pick = Some(door.word_for(&pick.value).to_string());
        let cwd = self.opts.cwd.to_string_lossy().into_owned();
        let servers = self.mcp_servers();
        let params = self.with_forced_level(self.with_extra_dirs(json!({"sessionId": session, "cwd": cwd, "mcpServers": servers})));
        let call = self.next_id();
        self.level.flight = Some(Flight { call, pick, since: self.now, reload, earlier_pick, earlier_now });
        out.push(Out::Agent(request(call, method, params)));
    }

    /// Whether `call` is the request of a pick that is on its way.
    pub(super) fn level_is_in_flight(&self, call: u64) -> bool {
        self.level.flight.as_ref().is_some_and(|flight| flight.call == call)
    }

    /// The agent answered the request of a pick. What it says is what the settings are, or it refused, and the chip goes back to what it held; what the person set meanwhile (the model, the
    /// mode) is asked again where the program that came up says something else, as when an agent wakes (`woke`); and what waited goes on.
    pub(super) fn level_answered(&mut self, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        let Some(flight) = self.level.flight.take() else {
            return;
        };
        let wanted: Vec<(String, String)> =
            self.settings.iter().filter(|setting| setting.id != flight.pick.id).map(|setting| (setting.id.clone(), setting.current.clone())).collect();
        let Flight { pick, earlier_pick, earlier_now, .. } = flight;
        let taken = result.is_ok();
        if !taken {
            // The program was not begun again: it runs at the level it had.
            self.level.pick = earlier_pick;
            self.level.now = earlier_now;
        }
        self.changed_told(&pick.id, &pick.before, &pick.value, result, out);
        // A pick that waits is what the chip shows, whatever came before it; and where this one was refused, the next goes back to what this one went back to.
        if let Some(last) = self.level.waiting.back().map(|last| (last.id.clone(), last.value.clone())) {
            if !taken && let Some(next) = self.level.waiting.front_mut() {
                next.before.clone_from(&pick.before);
            }
            self.set_current(&last.0, &last.1, out);
        }
        if taken {
            for (id, value) in wanted {
                self.change(&id, &value, out);
            }
        }
        if !self.level_gate(out) {
            self.next(out);
        }
    }

    /// A request of a pick that has had no answer for `LEVEL_WITHIN` is taken as refused (`no answer`), so that the Thread does not wait for ever.
    pub(super) fn level_tick(&mut self, out: &mut Vec<Out>) {
        if self.level.flight.as_ref().is_some_and(|flight| self.now.saturating_sub(flight.since) >= LEVEL_WITHIN) {
            let failure = Failure { code: INTERNAL_ERROR, message: "no answer".to_string(), data: None };
            self.level_answered(Err(failure), out);
        }
    }

    /// The program that was asked is gone or begun again: what was asked of it is not answered by the one that comes. The pick that is the Thread's own stays.
    pub(super) fn level_forget(&mut self) {
        self.level.flight = None;
        self.level.waiting.clear();
    }

    /// Where the level is told through the door, the effort that the chip holds is the level that was told, for what the adapter reports is its own (its option's value is never the level
    /// of the environment that the program was begun with). A level that is not one of the choices is left as the adapter says it.
    pub(super) fn keep_level(&self, settings: &mut [chat::Setting]) {
        let Some(now) = self.level.now.as_deref() else {
            return;
        };
        let held = self
            .level
            .waiting
            .back()
            .map(|pick| pick.value.clone())
            .or_else(|| self.level.flight.as_ref().map(|flight| flight.pick.value.clone()))
            .unwrap_or_else(|| self.level_choice(now));
        if let Some(setting) = settings.iter_mut().find(|setting| is_effort(setting))
            && setting.choices.iter().any(|choice| choice.value == held)
        {
            setting.current = held;
        }
    }
}

//! What each agent can do in a Thread, in one table keyed by the agent (`VendorId`): its plan mode and the card that asks to approve a plan, going back to its
//! session after the app was closed, a change of model and of effort, the three ways to answer a permission, questions, Stop, helpers, pictures in a message and
//! slash commands.
//!
//! One file and not a slice at the end of every card, because the sixteen cells are a single question asked of all thirteen agents at once, and the tests below
//! read the table as one: each cell names what shows it, and a test holds the table to the recorded starts of the agents.
//!
//! A cell is `Yes` with what shows it, `No` with how it is known that the agent cannot, or `Unknown`, which a row does not list: nothing recorded here says either. What shows a
//! `Yes` is a capture (a file of what a real agent sent, in `src/vendors/traces/`, `src/acp/tests/wires/` or `src/acp/tests/real_asks/`), a test, or what the agent says at its
//! start (`initialize` or `session/new`). The window draws a control for a `Yes` and for an `Unknown`, and none for a `No`, greyed or not; an `Unknown` that fails because the
//! agent has no such method says so in one line and is a `No` for the rest of that run (`Run::learn_no`).
//!
//! A note puts the name of a capture, of a test and of the agent's own message between backticks, as the program's other strings do for a file or a command: the lint of the words
//! (`words_insiders_tests`) reads what is outside them, and the notes are for the person who reads the table, never drawn in the window.
//!
//! What the agent says at its start is stronger than the card (`Run`): a program that is newer or older than the capture is not held to it. The card is what the Thread believes
//! before the agent has spoken, and where it says nothing.

use super::VendorId;
use crate::chat::Setting;
use serde_json::Value;
use std::fmt;

/// What the table says of one thing an agent can do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    /// The agent does it; the words say what shows it.
    Yes(&'static str),
    /// The agent cannot; the words say how it is known.
    No(&'static str),
    /// Nothing recorded says either.
    Unknown,
}

impl Cap {
    /// Whether a control for it is drawn: for a `Yes` and for an `Unknown`, never for a `No`.
    pub const fn draws(self) -> bool {
        !matches!(self, Cap::No(_))
    }

    pub const fn is_no(self) -> bool {
        matches!(self, Cap::No(_))
    }

    #[cfg(any(test, test_support))]
    pub const fn is_yes(self) -> bool {
        matches!(self, Cap::Yes(_))
    }
}

/// A cell as the table's file of notes words it: `yes (what shows it)`, `no (how it is known)` or `unknown`.
impl fmt::Display for Cap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cap::Yes(why) => write!(f, "yes ({why})"),
            Cap::No(why) => write!(f, "no ({why})"),
            Cap::Unknown => f.write_str("unknown"),
        }
    }
}

/// What a cell of a `Run` stands on (`Run::stands_on`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stands {
    /// The card's row: a capture or a test of this agent, and nothing the agent said in this run.
    Card,
    /// What the agent said at its start in this run.
    Said,
    /// What the agent refused in this run (`Run::learn_no`).
    Refused,
}

/// The things of a Thread that depend on the agent, one for each column of the table.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Which {
    /// A mode that plans and changes nothing (`plan`, and Droid's `spec`).
    PlanEnter,
    /// Its plan reaches the Thread as the card that asks to approve it.
    PlanCard,
    /// The card's approval goes back to the agent and it builds.
    PlanApprove,
    /// The card's refusal goes back and the agent plans on.
    PlanReject,
    /// Words in the field tell the agent what to change in the plan.
    PlanEdit,
    /// The Thread goes back to the agent's session after the app was closed.
    Resume,
    /// The model is changed in the middle of a session.
    Model,
    /// The effort is changed in the middle of a session.
    Effort,
    AllowOnce,
    AllowAlways,
    Deny,
    /// Its own question reaches the Thread as a card (or Cursio's tool is the one that asks).
    Questions,
    /// Stop reaches the agent.
    Cancel,
    /// Its helpers are shown as cards.
    Helpers,
    /// A picture can be sent in a message.
    Images,
    /// Its slash commands are listed.
    Commands,
}

impl Which {
    /// Every column, in the order of the table.
    #[cfg(any(test, test_support))]
    pub const ALL: [Which; 16] = [
        Which::PlanEnter,
        Which::PlanCard,
        Which::PlanApprove,
        Which::PlanReject,
        Which::PlanEdit,
        Which::Resume,
        Which::Model,
        Which::Effort,
        Which::AllowOnce,
        Which::AllowAlways,
        Which::Deny,
        Which::Questions,
        Which::Cancel,
        Which::Helpers,
        Which::Images,
        Which::Commands,
    ];

    /// The name of the column.
    #[cfg(any(test, test_support))]
    pub const fn key(self) -> &'static str {
        match self {
            Which::PlanEnter => "plan_enter",
            Which::PlanCard => "plan_card",
            Which::PlanApprove => "plan_approve",
            Which::PlanReject => "plan_reject",
            Which::PlanEdit => "plan_edit",
            Which::Resume => "resume",
            Which::Model => "model",
            Which::Effort => "effort",
            Which::AllowOnce => "allow_once",
            Which::AllowAlways => "allow_always",
            Which::Deny => "deny",
            Which::Questions => "questions",
            Which::Cancel => "cancel",
            Which::Helpers => "helpers",
            Which::Images => "images",
            Which::Commands => "commands",
        }
    }

    /// The thing that changing `setting` to `value` is, where the table has a column for it: the model, the effort, or going into the mode that plans. None for any other setting
    /// (a mode that does not plan, an option of the agent's own): a refusal of one of those is not one of the table's.
    pub fn of_change(setting: &Setting, value: &str) -> Option<Which> {
        if is_model(setting) {
            Some(Which::Model)
        } else if is_effort(setting) {
            Some(Which::Effort)
        } else if is_mode(setting) && is_plan_word(value) {
            Some(Which::PlanEnter)
        } else {
            None
        }
    }
}

/// The words that agents use for the mode that plans and changes nothing: `plan` for all of them but Droid, whose own word for it is `spec`.
fn is_plan_word(word: &str) -> bool {
    word.eq_ignore_ascii_case("plan") || word.eq_ignore_ascii_case("spec")
}

fn is_model(setting: &Setting) -> bool {
    setting.category == "model" || setting.id == "model"
}

fn is_effort(setting: &Setting) -> bool {
    setting.category == "thought_level" || setting.id == "thought_level"
}

/// A setting that holds the agent's mode: its `mode`, Droid's autonomy level, Codex's collaboration mode.
fn is_mode(setting: &Setting) -> bool {
    setting.category == "mode" || setting.category == "collaboration_mode" || setting.id == "mode"
}

/// One agent's row: the cells that are a `Yes` or a `No`. A cell that is not in it is `Unknown`.
pub type Row = &'static [(Which, Cap)];

/// The row of a program that no card names: it lists nothing.
const NO_CARD: Row = &[];

/// The cell of a row.
fn cell(row: Row, which: Which) -> Cap {
    row.iter().find(|(own, _)| *own == which).map_or(Cap::Unknown, |(_, cap)| *cap)
}

/// The row of one agent.
pub const fn of(id: VendorId) -> Row {
    match id {
        VendorId::Claude => CLAUDE,
        VendorId::Codex => CODEX,
        VendorId::Omp => OMP,
        VendorId::Pi => PI,
        VendorId::Cursor => CURSOR,
        VendorId::OpenCode => OPENCODE,
        VendorId::Gemini => GEMINI,
        VendorId::Grok => GROK,
        VendorId::Dsh => DSH,
        VendorId::Droid => DROID,
        VendorId::Hermes => HERMES,
        VendorId::Antigravity => ANTIGRAVITY,
        VendorId::Devin => DEVIN,
        #[cfg(any(test, test_support))]
        VendorId::Tenth => &[],
    }
}

/// What one running Thread knows of its agent: the card's row, then what the agent said at its start, then what it refused. What the agent says wins over the card, and what it
/// refused wins over both for the rest of the run; nothing the agent has not said changes a cell to `No` (an agent that lists its models after its session opened has said nothing yet).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    card: Row,
    /// What the agent said and what it refused in this run; the last word on a cell wins.
    said: Vec<(Which, Cap)>,
    /// The things that were learned as `No` in this run, so that each is said once.
    learned: Vec<Which>,
}

impl Default for Run {
    fn default() -> Run {
        Run::of_card(None)
    }
}

impl Run {
    /// A Thread of the agent whose card is `card`, or of one that no card names (a program added by its command): nothing is known of it, so every control it reports is drawn.
    pub fn of_card(card: Option<VendorId>) -> Run {
        Run { card: card.map_or(NO_CARD, of), said: Vec::new(), learned: Vec::new() }
    }

    pub fn get(&self, which: Which) -> Cap {
        self.said.iter().rev().find(|(own, _)| *own == which).map_or_else(|| cell(self.card, which), |(_, cap)| *cap)
    }

    /// Whether a control for it is drawn.
    pub fn draws(&self, which: Which) -> bool {
        self.get(which).draws()
    }

    /// What the agent said in its answer to `initialize`: whether it goes back to a session (`loadSession`, or `sessionCapabilities.resume`) and whether it takes a picture
    /// (`promptCapabilities.image`). A word that is not there is a `No`: the protocol's own default for a capability is that the agent does not have it.
    pub fn at_initialize(&mut self, result: &Value) {
        let can = result.get("agentCapabilities").unwrap_or(&Value::Null);
        let loads = can.get("loadSession").and_then(Value::as_bool).unwrap_or(false);
        let resumes = can.get("sessionCapabilities").and_then(|sessions| sessions.get("resume")).is_some_and(|resume| !resume.is_null());
        let image = can.get("promptCapabilities").and_then(|prompts| prompts.get("image")).and_then(Value::as_bool).unwrap_or(false);
        self.hear_initialize(loads || resumes, image);
    }

    /// The two words of `at_initialize`, for a reader that has them and not the answer they were read from (a window is told what the agent said, not the answer itself).
    fn hear_initialize(&mut self, goes_back: bool, image: bool) {
        self.hear(Which::Resume, goes_back, "the agent says so in `initialize`", "the agent says so in `initialize`: neither loadSession nor resume");
        self.hear(Which::Images, image, "the agent says so in `initialize`", "the agent says so in `initialize`: promptCapabilities.image is not true");
    }

    /// The run of a Thread as a window knows it from what the agent said of itself (`session_actions::Said`): the card's row, then the agent's two words when it answered
    /// `initialize` at all (`said` is `(goes back to a session, takes a picture)`), then what it refused. The same cells as the engine's own `Run` has, made without the answer.
    pub fn told(card: Option<VendorId>, said: Option<(bool, bool)>, refused: &[Which]) -> Run {
        let mut run = Run::of_card(card);
        if let Some((goes_back, image)) = said {
            run.hear_initialize(goes_back, image);
        }
        for which in refused {
            run.learn_no(*which);
        }
        run
    }

    /// What a cell stands on in this run: the card's row, the agent's own word, or a refusal. For a reader that has to tell a cell the agent confirmed from one that only the card records.
    pub fn stands_on(&self, which: Which) -> Stands {
        if self.learned.contains(&which) {
            Stands::Refused
        } else if self.said.iter().any(|(own, _)| *own == which) {
            Stands::Said
        } else {
            Stands::Card
        }
    }

    /// What the agent listed when its session began: a model, a level of effort, a mode that plans. Only a `Yes` is told by what is listed; what is not there yet is nothing said.
    pub fn at_settings(&mut self, settings: &[Setting]) {
        let plans = |setting: &Setting| is_mode(setting) && setting.choices.iter().any(|choice| is_plan_word(&choice.value) || is_plan_word(&choice.name));
        if settings.iter().any(is_model) {
            self.hear(Which::Model, true, "the agent says so in `session/new`", "");
        }
        if settings.iter().any(is_effort) {
            self.hear(Which::Effort, true, "the agent says so in `session/new`", "");
        }
        if settings.iter().any(plans) {
            self.hear(Which::PlanEnter, true, "the agent says so in `session/new`", "");
        }
    }

    /// The agent's own word for a cell, a `Yes` or a `No`; what was refused in this run is not taken back by it.
    fn hear(&mut self, which: Which, yes: bool, yes_words: &'static str, no_words: &'static str) {
        if self.learned.contains(&which) {
            return;
        }
        self.said.retain(|(own, _)| *own != which);
        self.said.push((which, if yes { Cap::Yes(yes_words) } else { Cap::No(no_words) }));
    }

    /// The agent answered a request for it that it has no such method: the cell is a `No` for the rest of the run. True the first time, so that it is said once, and false where it
    /// was a `No` already.
    pub fn learn_no(&mut self, which: Which) -> bool {
        if self.learned.contains(&which) || self.get(which).is_no() {
            return false;
        }
        self.learned.push(which);
        self.said.push((which, Cap::No("the agent answered that it has no such method")));
        true
    }

    /// The settings that a window is told of, as the table draws them: the model's and the effort's are left out where their column is a `No` (the agent refused the change in
    /// this run), and a mode that has a choice of planning loses that choice where its column is a `No`, and the mode itself when that leaves it nothing to choose between.
    pub fn drawn(&self, settings: &[Setting]) -> Vec<Setting> {
        let mut shown = Vec::with_capacity(settings.len());
        for setting in settings {
            if (is_model(setting) && !self.draws(Which::Model)) || (is_effort(setting) && !self.draws(Which::Effort)) {
                continue;
            }
            if is_mode(setting) && !self.draws(Which::PlanEnter) && setting.choices.iter().any(|choice| is_plan_word(&choice.value)) {
                let mut mode = setting.clone();
                mode.choices.retain(|choice| !is_plan_word(&choice.value));
                if mode.choices.len() > 1 {
                    shown.push(mode);
                }
                continue;
            }
            shown.push(setting.clone());
        }
        shown
    }
}

use Cap::{No, Yes};

const CLAUDE: Row = &[
    (Which::PlanEnter, Yes("proved: capture `src/acp/tests/wires/claude-0.99.0-handshake.jsonl` (mode plan); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::PlanCard, Yes("proved: test `acp::tests::plan_body::a_plan_that_claude_asks_to_approve_reaches_the_window_whole_as_written`")),
    (Which::PlanApprove, Yes("proved: test `chat_ui::window_tests::plan_answer::keep_planning_lets_the_plan_go_with_the_offer_it_had_and_implement_approves_it_with_its_own`")),
    (Which::PlanReject, Yes("proved: test `chat_ui::window_tests::plan_answer::keep_planning_lets_the_plan_go_with_the_offer_it_had_and_implement_approves_it_with_its_own`")),
    (Which::PlanEdit, Yes("proved: test `chat_ui::window_tests::plan_answer::words_in_the_field_let_the_plan_go_and_go_on_as_a_steer_and_never_implement_it`")),
    (Which::Resume, Yes("the agent says so in `initialize`: capture `src/acp/tests/wires/claude-0.99.0-handshake.jsonl` (loadSession and resume)")),
    (Which::Model, Yes("proved: capture `src/acp/tests/wires/claude-0.99.0-handshake.jsonl` (option model); test `acp::tests::real_options`")),
    (Which::Effort, Yes("proved: capture `src/acp/tests/wires/claude-0.99.0-handshake.jsonl` (option effort); capture `src/acp/tests/captures/claude-background-command.jsonl` (the option effort, and the levels of four of its five models); test `acp::tests::real_effort_levels::a_real_claude_code_says_the_levels_of_effort_of_four_of_its_five_models_and_lists_an_option_of_effort_too`; test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::AllowOnce, Yes("proved: test `acp::tests::ask_cells::a_permission_is_answered_with_the_id_of_an_option_that_the_agent_listed_whichever_way_it_is_dismissed`")),
    (Which::AllowAlways, Yes("proved: test `acp::tests::ask_cells::a_permission_is_answered_with_the_id_of_an_option_that_the_agent_listed_whichever_way_it_is_dismissed`")),
    (Which::Deny, Yes("proved: test `acp::tests::ask_cells::a_permission_is_answered_with_the_id_of_an_option_that_the_agent_listed_whichever_way_it_is_dismissed`")),
    (Which::Questions, Yes("proved: test `acp::tests::ask_cells::claude_code_asks_one_question_and_the_card_has_all_of_it_and_not_only_its_label`")),
    (Which::Cancel, Yes("proved: test `acp::tests::stop_cancel_first`")),
    (Which::Helpers, Yes("proved: test `acp::tests::claude_helpers_visible`")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/acp/tests/wires/claude-0.99.0-handshake.jsonl` (promptCapabilities.image)")),
    (Which::Commands, Yes("proved: capture `src/acp/tests/wires/claude-0.99.0-handshake.jsonl` (44 commands in available_commands_update); test `acp::tests::recorded_handshakes::the_thread_shows_what_a_real_claude_agent_says_of_its_modes_models_effort_and_ultracode`")),
];

const CODEX: Row = &[
    (Which::PlanEnter, Yes("proved: capture `src/acp/tests/wires/codex-2.3.0-handshake.jsonl` (option collaboration_mode, value plan); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::PlanCard, Yes("proved: test `acp::tests::plan_body::the_plan_that_codex_asks_to_implement_is_read_from_its_raw_input_and_the_card_has_it_once`")),
    (Which::PlanApprove, Yes("proved: test `chat_ui::window_tests::plan_answer::keep_planning_lets_the_plan_go_with_the_offer_it_had_and_implement_approves_it_with_its_own`")),
    (Which::PlanReject, Yes("proved: test `chat_ui::window_tests::plan_answer::keep_planning_lets_the_plan_go_with_the_offer_it_had_and_implement_approves_it_with_its_own`")),
    (Which::PlanEdit, Yes("proved: test `chat_ui::window_tests::plan_answer::words_in_the_field_let_the_plan_go_and_go_on_as_a_steer_and_never_implement_it`")),
    (Which::Resume, Yes("the agent says so in `initialize`: capture `src/acp/tests/wires/codex-2.3.0-handshake.jsonl` (loadSession and resume)")),
    (Which::Model, Yes("proved: capture `src/acp/tests/wires/codex-2.3.0-handshake.jsonl` (option model); test `acp::tests::real_options::codexs_fast_mode_and_collaboration_mode_are_learned_whole_and_each_is_changed_in_its_own_shape`")),
    (Which::Effort, Yes("proved: capture `src/acp/tests/wires/codex-2.3.0-handshake.jsonl` (option reasoning_effort); capture `src/acp/tests/captures/codex-2.13.0-command-stopped.jsonl` (the newer Codex lists no option of effort and says the levels in the _meta of eleven of its twelve models); test `acp::tests::real_effort_levels::a_real_codex_says_the_levels_of_effort_of_eleven_of_its_twelve_models_and_lists_no_option_of_effort`; test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::Questions, Yes("proved: test `acp::tests::ask_cells::codex_asks_in_its_plan_mode_and_the_card_has_each_question_its_rows_and_a_line_of_its_own`")),
    (Which::Cancel, Yes("proved: test `acp::tests::stop_cancel_first`")),
    (Which::Helpers, Yes("proved: test `acp::tests::codex_helper_card`")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/acp/tests/wires/codex-2.3.0-handshake.jsonl` (promptCapabilities.image)")),
    (Which::Commands, Yes("proved: capture `src/acp/tests/captures/codex-2.13.0-command-stopped.jsonl` (18 commands in available_commands_update); test `acp::tests::options::the_commands_of_the_agent_are_told_to_a_window_once_and_again_to_one_that_comes_later`")),
];

const OMP: Row = &[
    (Which::PlanEnter, No("the agent says so: over rpc, its default, omp offers no mode (test `chat_ui::window_tests::omp_plan_held`); over omp acp it lists plan (capture `src/acp/tests/wires/omp-18.13.3-acp-handshake.jsonl`)")),
    (Which::PlanCard, No("the agent says so: no plan mode over rpc (test `chat_ui::window_tests::omp_plan_held`)")),
    (Which::PlanApprove, No("the agent says so: no plan mode over rpc (test `chat_ui::window_tests::omp_plan_held`)")),
    (Which::PlanReject, No("the agent says so: no plan mode over rpc (test `chat_ui::window_tests::omp_plan_held`)")),
    (Which::PlanEdit, No("the agent says so: no plan mode over rpc (test `chat_ui::window_tests::omp_plan_held`)")),
    (Which::Resume, Yes("proved: test `acp::tests::omp_resume_id`; capture `src/acp/tests/wires/omp-18.13.3-acp-handshake.jsonl` (loadSession and resume)")),
    (Which::Model, Yes("proved: test `acp::tests::omp_chip_once`; capture `src/acp/tests/wires/omp-18.13.3-acp-handshake.jsonl` (option model)")),
    (Which::Effort, Yes("proved: capture `src/acp/tests/wires/omp-18.13.3-acp-handshake.jsonl` (option thinking); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::Questions, Yes("proved: test `acp::tests::ask_cells::omp_asks_in_its_rpc_ui_mode_and_the_card_has_the_questions_and_omp_is_answered_in_its_own_frame`")),
    (Which::Helpers, Yes("proved: test `acp::tests::omp_helper_card`")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/acp/tests/wires/omp-18.13.3-acp-handshake.jsonl` (promptCapabilities.image, over omp acp)")),
    (Which::Commands, Yes("proved: test `acp::tests::omp_chip_once` (the commands of a Thread's start)")),
];

const PI: Row = &[
    (Which::PlanEnter, No("the agent says so: session/new lists no plan mode (capture `src/vendors/traces/pi/pi_first.jsonl`)")),
    (Which::PlanCard, No("the agent says so: no plan mode (capture `src/vendors/traces/pi/pi_first.jsonl`)")),
    (Which::PlanApprove, No("the agent says so: no plan mode (capture `src/vendors/traces/pi/pi_first.jsonl`)")),
    (Which::PlanReject, No("the agent says so: no plan mode (capture `src/vendors/traces/pi/pi_first.jsonl`)")),
    (Which::PlanEdit, No("the agent says so: no plan mode (capture `src/vendors/traces/pi/pi_first.jsonl`)")),
    (Which::Resume, Yes("the agent says so in `initialize`: capture `src/acp/tests/wires/pi-0.0.34-handshake-unsigned.jsonl` (loadSession; no Thread of pi was seen to come back with its history)")),
    (Which::Model, Yes("proved: capture `src/vendors/traces/pi/pi_first.jsonl` (option model); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::Effort, Yes("proved: capture `src/vendors/traces/pi/pi_first.jsonl` (option thought_level); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::AllowOnce, No("the agent says so: it has no approval step and runs a tool call without asking (as src/vendors/pi.rs quotes it)")),
    (Which::AllowAlways, No("the agent says so: it has no approval step and runs a tool call without asking (as src/vendors/pi.rs quotes it)")),
    (Which::Deny, No("the agent says so: it has no approval step and runs a tool call without asking (as src/vendors/pi.rs quotes it)")),
    (Which::Cancel, Yes("proved: test `acp::tests::stop_cancel_first`")),
    (Which::Helpers, No("the agent says so: its own readme says it has no subagents, on purpose (as src/vendors/pi.rs quotes it)")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/acp/tests/wires/pi-0.0.34-handshake-unsigned.jsonl` (promptCapabilities.image)")),
    (Which::Commands, Yes("proved: capture `src/vendors/traces/pi/pi_first.jsonl` (9 commands in available_commands_update); test `acp::trace_cells_tests::cells_replay_expected_events`")),
];

const CURSOR: Row = &[
    (Which::PlanEnter, Yes("proved: capture `src/acp/tests/captures/cursor-2026-11-25-long-command.jsonl` (option mode, value plan); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::PlanCard, Yes("proved: test `acp::tests::dialects::cursors_plan_is_shown_and_accepted_or_not`")),
    (Which::PlanApprove, Yes("proved: test `acp::tests::dialects::cursors_plan_is_shown_and_accepted_or_not`")),
    (Which::PlanReject, Yes("proved: test `acp::tests::dialects::cursors_plan_is_shown_and_accepted_or_not`")),
    (Which::PlanEdit, Yes("proved: test `acp::tests::ask_cells::a_plan_is_answered_in_the_words_of_its_agent_and_a_dismissed_one_is_answered_cancelled`")),
    (Which::Resume, Yes("the agent says so in `initialize`: capture `src/acp/tests/captures/cursor-2026-11-25-long-command.jsonl` (loadSession)")),
    (Which::Model, Yes("proved: capture `src/acp/tests/captures/cursor-2026-11-25-long-command.jsonl` (option model); test `acp::tests::cursor_pairs`; test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::AllowOnce, Yes("proved: test `acp::tests::ask_cells::cursor_agent_is_answered_with_the_ids_it_listed_and_the_words_of_the_person_as_free_text`")),
    (Which::AllowAlways, Yes("proved: test `acp::tests::ask_cells::cursor_agent_is_answered_with_the_ids_it_listed_and_the_words_of_the_person_as_free_text`")),
    (Which::Deny, Yes("proved: test `acp::tests::ask_cells::cursor_agent_is_answered_with_the_ids_it_listed_and_the_words_of_the_person_as_free_text`")),
    (Which::Questions, Yes("proved: test `acp::tests::dialects::cursors_questions_are_asked_one_after_the_other_and_answered_together`")),
    (Which::Cancel, Yes("proved: test `acp::tests::stop_cancel_first`")),
    (Which::Helpers, Yes("proved: test `acp::tests::cursor_helper_blocks`")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/acp/tests/captures/cursor-2026-11-25-long-command.jsonl` (promptCapabilities.image)")),
    (Which::Commands, Yes("proved: capture `src/acp/tests/captures/cursor-2026-11-25-long-command.jsonl` (19 commands in available_commands_update); test `acp::tests::options::the_commands_of_the_agent_are_told_to_a_window_once_and_again_to_one_that_comes_later`")),
];

const OPENCODE: Row = &[
    (Which::PlanEnter, Yes("proved: capture `src/vendors/traces/opencode/opencode_helpers.jsonl` (option mode, value plan); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::Resume, Yes("proved: capture `src/vendors/traces/opencode/opencode_helpers.jsonl` (loadSession); test `acp::tests::asleep_opencode`")),
    (Which::Model, Yes("proved: capture `src/vendors/traces/opencode/opencode_helpers.jsonl` (option model); test `acp::tests::opencode_model_ids`; test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::Effort, Yes("proved: capture `src/vendors/traces/opencode/opencode_helpers.jsonl` (option effort); test `acp::tests::session_picks_load`; test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::AllowOnce, Yes("proved: test `acp::tests::ask_cells` (opencode_permission: once, always, reject)")),
    (Which::AllowAlways, Yes("proved: test `acp::tests::ask_cells` (opencode_permission: once, always, reject)")),
    (Which::Deny, Yes("proved: test `acp::tests::ask_cells` (opencode_permission: once, always, reject)")),
    (Which::Questions, Yes("proved: capture `src/acp/tests/captures/opencode-2026-12-11-question-36d0.jsonl` (a form of three choices came by elicitation/create, the Thread answered with the first, and the turn went on to its end); test `acp::tests::recorded_questions::every_recorded_question_of_devin_and_opencode_is_shown_with_its_choices_and_answered_as_it_was`")),
    (Which::Cancel, Yes("proved: capture `src/vendors/traces/opencode/opencode_helper_stop.jsonl`; test `acp::trace_cells_tests::cells_replay_expected_events`")),
    (Which::Helpers, Yes("proved: test `acp::tests::opencode_helpers`")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/vendors/traces/opencode/opencode_helpers.jsonl` (promptCapabilities.image)")),
    (Which::Commands, Yes("proved: capture `src/vendors/traces/opencode/opencode_helpers.jsonl` (8 commands in available_commands_update); test `acp::trace_cells_tests::cells_replay_expected_events`")),
];

const GEMINI: Row = &[
    (Which::PlanEnter, Yes("proved: capture `src/vendors/traces/gemini/gemini_read.jsonl` (mode plan, Gemini CLI 0.68.0); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::PlanCard, Yes("proved: test `acp::tests::gemini_plan_card::the_approval_to_leave_plan_mode_is_the_plan_that_the_session_wrote_to_the_file_it_names_and_its_title_says_no_path`")),
    (Which::PlanApprove, Yes("proved: test `chat_ui::window_tests::plan_answer::keep_planning_lets_the_plan_go_with_the_offer_it_had_and_implement_approves_it_with_its_own`")),
    (Which::PlanReject, Yes("proved: test `chat_ui::window_tests::plan_answer::keep_planning_lets_the_plan_go_with_the_offer_it_had_and_implement_approves_it_with_its_own`")),
    (Which::PlanEdit, Yes("proved: test `chat_ui::window_tests::plan_answer::words_in_the_field_let_the_plan_go_and_go_on_as_a_steer_and_never_implement_it`")),
    (Which::Resume, Yes("the agent says so in `initialize`: capture `src/vendors/traces/gemini/gemini_resume.jsonl` (loadSession)")),
    (Which::Model, Yes("proved: test `acp::tests::gemini_dialect::the_mode_and_the_model_of_gemini_are_asked_for_with_the_older_methods_that_its_page_names`")),
    (Which::Effort, No("the agent says so: session/new lists no thought level (capture `src/vendors/traces/gemini/gemini_read.jsonl`)")),
    (Which::AllowOnce, Yes("proved: capture `src/acp/tests/real_asks/gemini-0.72.1-shell.json` (allow_once); test `acp::tests::real_asks::every_option_of_the_three_real_asks_goes_back_by_the_id_its_agent_gave_it_the_ones_that_say_always_or_never_too`")),
    (Which::AllowAlways, Yes("proved: capture `src/acp/tests/real_asks/gemini-0.72.1-shell.json` (allow_always); test `acp::tests::real_asks::every_option_of_the_three_real_asks_goes_back_by_the_id_its_agent_gave_it_the_ones_that_say_always_or_never_too`")),
    (Which::Deny, Yes("proved: capture `src/acp/tests/real_asks/gemini-0.72.1-shell.json` (reject_once); test `acp::tests::real_asks::every_option_of_the_three_real_asks_goes_back_by_the_id_its_agent_gave_it_the_ones_that_say_always_or_never_too`")),
    (Which::Questions, Yes("proved: test `acp::tests::gemini_question_tool`")),
    (Which::Cancel, Yes("proved: capture `src/vendors/traces/gemini/gemini_question_stop.jsonl`; test `acp::trace_cells_tests::cells_replay_expected_events`")),
    (Which::Helpers, Yes("proved: test `acp::tests::gemini_helper_card`")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/vendors/traces/gemini/gemini_helper.jsonl` (promptCapabilities.image)")),
    (Which::Commands, Yes("proved: capture `src/vendors/traces/gemini/gemini_helper.jsonl` (20 commands in available_commands_update); test `acp::trace_cells_tests::cells_replay_expected_events`")),
];

const GROK: Row = &[
    (Which::PlanEnter, No("the agent says so: session/new lists the option model only and no mode (capture `src/vendors/traces/grok/grok_helper.jsonl`); a program that lists a mode that plans says so when it starts, and the Thread follows it")),
    (Which::PlanCard, No("the agent says so: session/new lists no mode that plans, so it asks for no plan to read (capture `src/vendors/traces/grok/grok_helper.jsonl`)")),
    (Which::PlanApprove, No("the agent says so: session/new lists no mode that plans, so there is no plan to approve (capture `src/vendors/traces/grok/grok_helper.jsonl`)")),
    (Which::PlanReject, No("the agent says so: session/new lists no mode that plans, so there is no plan to turn down (capture `src/vendors/traces/grok/grok_helper.jsonl`)")),
    (Which::PlanEdit, No("the agent says so: session/new lists no mode that plans, so there is no plan to change (capture `src/vendors/traces/grok/grok_helper.jsonl`)")),
    (Which::Resume, Yes("the agent says so in `initialize`: capture `src/vendors/traces/grok/grok_helper.jsonl` (loadSession and resume)")),
    (Which::Model, Yes("proved: capture `src/vendors/traces/grok/grok_helper.jsonl` (option model); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::Effort, No("the agent says so: session/new lists the option model only (capture `src/vendors/traces/grok/grok_helper.jsonl`)")),
    (Which::AllowOnce, Yes("proved: capture `src/acp/tests/real_asks/grok-1.0.106-bash.json` (allow_once); test `acp::tests::real_asks::every_option_of_the_three_real_asks_goes_back_by_the_id_its_agent_gave_it_the_ones_that_say_always_or_never_too`")),
    (Which::AllowAlways, Yes("proved: capture `src/acp/tests/real_asks/grok-1.0.106-bash.json` (allow_always); test `acp::tests::real_asks::every_option_of_the_three_real_asks_goes_back_by_the_id_its_agent_gave_it_the_ones_that_say_always_or_never_too`")),
    (Which::Deny, Yes("proved: capture `src/acp/tests/real_asks/grok-1.0.106-bash.json` (reject_once and reject_always); test `acp::tests::real_asks::every_option_of_the_three_real_asks_goes_back_by_the_id_its_agent_gave_it_the_ones_that_say_always_or_never_too`")),
    (Which::Questions, Yes("proved: test `acp::tests::grok_ask_question`")),
    (Which::Cancel, Yes("proved: test `acp::tests::stop_cancel_first`")),
    (Which::Helpers, Yes("proved: test `acp::tests::grok_helper_meta`")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/vendors/traces/grok/grok_helper.jsonl` (promptCapabilities.image)")),
    (Which::Commands, Yes("proved: capture `src/vendors/traces/grok/grok_helper.jsonl` (9 commands in available_commands_update); test `acp::trace_cells_tests::cells_replay_expected_events`")),
];

const DSH: Row = &[
    (Which::PlanEnter, Yes("proved: test `acp::tests::dsh_sdk_wired::commands::choosing_plan_in_the_mode_control_asks_dsh_for_its_own_plan_mode_and_agent_takes_it_off` (over its SDK route, off until the person turns it on)")),
    (Which::PlanCard, Yes("proved: test `acp::tests::dsh_sdk_wired::plan_card::the_plan_that_dsh_writes_is_the_card_of_a_plan_that_approve_answers` (over its SDK route, off until the person turns it on)")),
    (Which::PlanApprove, Yes("proved: test `acp::tests::dsh_sdk_wired::plan_card::the_plan_that_dsh_writes_is_the_card_of_a_plan_that_approve_answers` (over its SDK route, off until the person turns it on)")),
    (Which::PlanReject, Yes("proved: test `acp::tests::dsh_sdk_wired::plan_card::a_plan_that_is_sent_back_is_answered_with_the_label_that_asks_for_more_planning` (over its SDK route, off until the person turns it on)")),
    (Which::PlanEdit, Yes("proved: test `chat_ui::window_tests::plan_answer::words_in_the_field_let_the_plan_go_and_go_on_as_a_steer_and_never_implement_it` (over its SDK route, off until the person turns it on)")),
    (Which::Resume, Yes("proved: test `acp::dsh_sdk::tests::stop::the_new_process_opens_the_server_and_takes_the_session_back_by_the_same_id_before_it_does_anything_else` (over its SDK route, off until the person turns it on)")),
    (Which::Model, Yes("proved: capture `src/acp/tests/wires/dsh-0.0.1-handshake.jsonl` (option model, over its acp profile); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::Effort, Yes("proved: capture `src/acp/tests/wires/dsh-0.0.1-handshake.jsonl` (option reasoning_effort, over its acp profile); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::AllowOnce, Yes("proved: test `acp::dsh_sdk::tests::asks::a_decision_is_a_card_with_two_choices_and_no_third_in_the_words_of_the_agent` (over its SDK route, off until the person turns it on)")),
    (Which::AllowAlways, No("the agent says so: its decision has two choices and no third, over its SDK route that is off until the person turns it on (test `acp::dsh_sdk::tests::asks::a_decision_is_a_card_with_two_choices_and_no_third_in_the_words_of_the_agent`)")),
    (Which::Deny, Yes("proved: test `acp::dsh_sdk::tests::asks::what_the_person_chooses_is_what_the_server_is_told_and_what_is_not_a_choice_is_a_refusal` (over its SDK route, off until the person turns it on)")),
    (Which::Questions, Yes("proved: test `acp::dsh_sdk::tests::asks::what_the_person_answers_to_a_question_is_told_by_the_label_of_each_choice_and_by_the_id_of_each_question` (over its SDK route, off until the person turns it on)")),
    (Which::Cancel, Yes("proved: capture `src/acp/tests/wires/dsh-0.0.1-cancel.jsonl` (over its acp profile, a Stop ends the running command and the turn); test `acp::tests::recorded_dsh::a_real_dsh_that_is_stopped_ends_the_long_command_stopped_and_the_turn_stopped`; test `acp::dsh_sdk::tests::stop::a_stop_answers_the_turn_cancelled_at_once_and_asks_for_the_process_to_end_and_begin_again` (over its SDK route, off until the person turns it on)")),
    (Which::Helpers, Yes("proved: test `acp::tests::dsh_sdk_wired::helper_card` (over its SDK route, off until the person turns it on)")),
    (Which::Images, No("the agent says so: promptCapabilities.image is false over its acp profile, the route that is on by default (capture `src/acp/tests/wires/dsh-0.0.1-handshake.jsonl`); over its SDK route it takes pictures (test `acp::dsh_sdk::tests::steer::a_picture_the_server_cannot_take_is_said_and_not_dropped_in_silence`)")),
    (Which::Commands, Yes("proved: test `acp::tests::dsh_sdk_wired::commands` (over its SDK route, off until the person turns it on)")),
];

const DROID: Row = &[
    (Which::PlanEnter, Yes("proved: capture `src/vendors/traces/droid/droid_helper.jsonl` (option autonomy_level, value spec); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::PlanCard, Yes("proved: test `acp::tests::plan_body::the_spec_that_droid_asks_to_approve_has_its_plan_from_the_raw_input_and_each_of_its_five_offers_answers_with_its_own_id`")),
    (Which::PlanApprove, Yes("proved: test `acp::tests::plan_body::the_spec_that_droid_asks_to_approve_has_its_plan_from_the_raw_input_and_each_of_its_five_offers_answers_with_its_own_id`")),
    (Which::PlanReject, Yes("proved: test `acp::tests::plan_body::the_spec_that_droid_asks_to_approve_has_its_plan_from_the_raw_input_and_each_of_its_five_offers_answers_with_its_own_id`")),
    (Which::PlanEdit, Yes("proved: test `chat_ui::window_tests::plan_answer::words_in_the_field_let_the_plan_go_and_go_on_as_a_steer_and_never_implement_it`")),
    (Which::Resume, Yes("the agent says so in `initialize`: capture `src/vendors/traces/droid/droid_helper.jsonl` (loadSession and resume); capture `src/vendors/traces/droid/droid_resume.jsonl`")),
    (Which::Model, Yes("proved: capture `src/vendors/traces/droid/droid_helper.jsonl` (option model); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::Effort, Yes("proved: capture `src/vendors/traces/droid/droid_helper.jsonl` (option reasoning_effort); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::AllowOnce, Yes("proved: capture `src/acp/tests/real_asks/droid-1.25.0-normal.json` (allow_once); test `acp::tests::real_asks::every_option_of_the_three_real_asks_goes_back_by_the_id_its_agent_gave_it_the_ones_that_say_always_or_never_too`")),
    (Which::AllowAlways, Yes("proved: capture `src/acp/tests/real_asks/droid-1.25.0-normal.json` (allow_always); test `acp::tests::real_asks::every_option_of_the_three_real_asks_goes_back_by_the_id_its_agent_gave_it_the_ones_that_say_always_or_never_too`")),
    (Which::Deny, Yes("proved: capture `src/acp/tests/real_asks/droid-1.25.0-normal.json` (reject_once); test `acp::tests::real_asks::every_option_of_the_three_real_asks_goes_back_by_the_id_its_agent_gave_it_the_ones_that_say_always_or_never_too`")),
    (Which::Questions, Yes("proved: capture `src/acp/tests/captures/droid-1.25.0-ask-user-and-read.jsonl` (a form of a choice and a line beside it came by elicitation/create, the Thread answered the choice with its first row and the line with words, and the call ended with that answer); test `acp::tests::capture_rows::every_call_of_every_recording_is_a_row_that_says_what_the_agent_said_of_it`; test `acp::tests::recorded_questions::the_recorded_question_of_droid_is_asked_the_choice_first_and_the_line_beside_it_next_and_answered_as_it_was`")),
    (Which::Cancel, Yes("proved: test `acp::tests::stop_cancel_first`")),
    (Which::Helpers, Yes("proved: test `acp::tests::droid_helpers_held`")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/vendors/traces/droid/droid_helper.jsonl` (promptCapabilities.image)")),
    (Which::Commands, Yes("proved: capture `src/vendors/traces/droid/droid_helper.jsonl` (18 commands in available_commands_update); test `acp::trace_cells_tests::cells_replay_expected_events`")),
];

const HERMES: Row = &[
    (Which::PlanEnter, No("the agent says so: session/new lists the modes default, accept_edits and dont_ask (capture `src/vendors/traces/hermes/hermes_attachments.jsonl`)")),
    (Which::PlanCard, No("the agent says so: no plan mode (capture `src/vendors/traces/hermes/hermes_attachments.jsonl`)")),
    (Which::PlanApprove, No("the agent says so: no plan mode (capture `src/vendors/traces/hermes/hermes_attachments.jsonl`)")),
    (Which::PlanReject, No("the agent says so: no plan mode (capture `src/vendors/traces/hermes/hermes_attachments.jsonl`)")),
    (Which::PlanEdit, No("the agent says so: no plan mode (capture `src/vendors/traces/hermes/hermes_attachments.jsonl`)")),
    (Which::Resume, Yes("the agent says so in `initialize`: capture `src/vendors/traces/hermes/hermes_attachments.jsonl` (loadSession and resume)")),
    (Which::Model, Yes("proved: capture `src/vendors/traces/hermes/hermes_attachments.jsonl` (option model); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::Effort, Yes("proved: capture `src/vendors/traces/hermes/hermes_attachments.jsonl` (option reasoning_effort); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::AllowOnce, Yes("proved: capture `src/acp/tests/captures/hermes-0.23.2-search-run-read-write.jsonl` (allow_once was taken twice and both calls went on); test `acp::tests::capture_rows::the_write_that_hermes_was_approved_shows_the_change_it_was_asked_with`")),
    (Which::Deny, Yes("proved: capture `src/acp/tests/captures/hermes-0.23.2-search-run-read-write.jsonl` (reject_once, whose id is deny); test `acp::tests::permission_ways::a_card_of_a_captured_ask_that_is_let_go_of_is_answered_with_the_agents_own_no_and_nothing_is_allowed_by_itself`")),
    (Which::Questions, Yes("proved: test `acp::tests::hermes_question_tool`")),
    (Which::Cancel, Yes("proved: capture `src/vendors/traces/hermes/hermes_question_stop.jsonl`; test `acp::trace_cells_tests::cells_replay_expected_events`")),
    (Which::Helpers, Yes("proved: test `acp::tests::hermes_helper_card`")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/vendors/traces/hermes/hermes_attachments.jsonl` (promptCapabilities.image)")),
    (Which::Commands, Yes("proved: capture `src/vendors/traces/hermes/hermes_attachments.jsonl` (14 commands in available_commands_update); test `acp::trace_cells_tests::cells_replay_expected_events`")),
];

const ANTIGRAVITY: Row = &[
    (Which::PlanEnter, Yes("proved: capture `src/vendors/traces/antigravity/antigravity_helper.jsonl` (mode plan); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::PlanCard, Yes("proved: test `acp::tests::antigravity_plan::the_plan_is_its_words_and_the_file_has_no_row_and_the_turn_ends_with_a_card_of_one_button`")),
    (Which::PlanApprove, Yes("proved: test `acp::tests::antigravity_plan::proceed_in_plan_mode_goes_out_of_plan_into_the_mode_before_it_and_says_the_words`")),
    (Which::PlanReject, No("the agent says so: its plan is a file and asks nothing, so the card has Proceed only (test `acp::tests::antigravity_plan::a_card_that_is_let_go_of_sends_nothing_and_leaves_the_thread_where_it_was`)")),
    (Which::PlanEdit, Yes("proved: test `acp::tests::antigravity_plan::a_message_that_is_sent_instead_puts_the_card_away_and_is_the_only_thing_sent`")),
    (Which::Resume, Yes("the agent says so in `initialize`: capture `src/vendors/traces/antigravity/antigravity_helper.jsonl` (loadSession and resume); capture `src/vendors/traces/antigravity/antigravity_resume.jsonl`")),
    (Which::Model, Yes("proved: capture `src/vendors/traces/antigravity/antigravity_helper.jsonl` (option model); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::Effort, Yes("proved: capture `src/vendors/traces/antigravity/antigravity_helper.jsonl` (option thought_level); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::AllowOnce, Yes("proved: test `acp::trace_tests::a_held_request_is_answered_with_the_first_offer_that_allows_once_so_the_trace_goes_on`; capture `src/vendors/traces/antigravity/antigravity_tools.jsonl` (allow_once)")),
    (Which::AllowAlways, No("the agent says so: its one captured ask lists Allow and Deny only (capture `src/vendors/traces/antigravity/antigravity_tools.jsonl`)")),
    (Which::Deny, Yes("proved: capture `src/vendors/traces/antigravity/antigravity_tools.jsonl` (reject_once); test `acp::tests::permission_ways::every_option_of_a_captured_ask_is_told_with_the_way_its_own_kind_says_in_the_agents_order`")),
    (Which::Cancel, Yes("proved: test `acp::tests::stop_cancel_first`")),
    (Which::Helpers, Yes("proved: test `acp::tests::antigravity_helper_card`")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/vendors/traces/antigravity/antigravity_helper.jsonl` (promptCapabilities.image)")),
    (Which::Commands, Yes("proved: capture `src/vendors/traces/antigravity/antigravity_helper.jsonl` (11 commands in available_commands_update); test `acp::trace_cells_tests::cells_replay_expected_events`")),
];

const DEVIN: Row = &[
    (Which::PlanEnter, Yes("proved: capture `src/vendors/traces/devin/devin_helper.jsonl` (mode plan); test `vendors::thread_caps::tests::the_card_says_what_the_recorded_start_of_its_agent_says`")),
    (Which::Resume, Yes("the agent says so in `initialize`: capture `src/vendors/traces/devin/devin_helper.jsonl` (loadSession)")),
    // Mended to the new fact: the Thread says the one model that Devin is on (its option `model` holds a current value and an empty list) as the chip of its model, so the start does list a model, and the
    // cell is a yes for what the window draws. There is still no other model to pick in the Thread: a start gives Devin another with `--model`.
    (Which::Model, Yes("the agent says so in `session/new`: its option model holds the one model it is on and no list, so the chip names it and there is no other to pick (capture `src/vendors/traces/devin/devin_helper.jsonl`)")),
    (Which::Effort, No("the agent says so: session/new lists the options mode and model only (capture `src/vendors/traces/devin/devin_helper.jsonl`)")),
    (Which::AllowOnce, Yes("proved: capture `src/acp/tests/captures/devin-3000.14-background-sleep-and-read-shell.jsonl` (allow_once was taken and the call went on); test `acp::tests::capture_rows::every_call_of_every_recording_is_a_row_that_says_what_the_agent_said_of_it`")),
    (Which::AllowAlways, Yes("proved: capture `src/acp/tests/captures/devin-3000.14-background-command-cancel.jsonl` (four options of kind allow_always: this session, this project, all projects and bypass mode); test `acp::tests::permission_ways::whichever_option_of_a_captured_ask_is_chosen_goes_back_by_the_id_the_agent_gave_it`")),
    (Which::Deny, Yes("proved: capture `src/acp/tests/captures/devin-3000.14-background-command-cancel.jsonl` (reject_once); test `acp::tests::permission_ways::a_card_of_a_captured_ask_that_is_let_go_of_is_answered_with_the_agents_own_no_and_nothing_is_allowed_by_itself`")),
    (Which::Questions, Yes("proved: capture `src/acp/tests/captures/devin-2026-12-11-question-8759.jsonl` (a form of three choices came by elicitation/create, the Thread answered with the first, and the turn went on to its end); test `acp::tests::recorded_questions::every_recorded_question_of_devin_and_opencode_is_shown_with_its_choices_and_answered_as_it_was`")),
    (Which::Cancel, Yes("proved: test `acp::tests::stop_cancel_first`")),
    (Which::Helpers, Yes("proved: test `acp::tests::devin_helper_card`")),
    (Which::Images, Yes("the agent says so in `initialize`: capture `src/vendors/traces/devin/devin_helper.jsonl` (promptCapabilities.image)")),
    (Which::Commands, Yes("proved: capture `src/vendors/traces/devin/devin_helper.jsonl` (21 commands in available_commands_update); test `acp::trace_cells_tests::cells_replay_expected_events`")),
];

#[cfg(any(test, test_support))]
pub mod tests {
    use super::*;
    use crate::chat_options::fixtures;
    use serde_json::json;
    use std::collections::HashSet;

    /// The recorded start of each agent: the file of a real run that holds its answer to `initialize` and to `session/new`.
    pub const STARTS: [(VendorId, &str); 13] = [
        (VendorId::Claude, "core/src/acp/tests/wires/claude-0.99.0-handshake.jsonl"),
        (VendorId::Codex, "core/src/acp/tests/wires/codex-2.3.0-handshake.jsonl"),
        (VendorId::Omp, "core/src/acp/tests/wires/omp-18.13.3-acp-handshake.jsonl"),
        (VendorId::Pi, "core/src/vendors/traces/pi/pi_first.jsonl"),
        (VendorId::Cursor, "core/src/acp/tests/captures/cursor-2026-11-25-long-command.jsonl"),
        (VendorId::OpenCode, "core/src/vendors/traces/opencode/opencode_helpers.jsonl"),
        (VendorId::Gemini, "core/src/vendors/traces/gemini/gemini_read.jsonl"),
        (VendorId::Grok, "core/src/vendors/traces/grok/grok_helper.jsonl"),
        (VendorId::Dsh, "core/src/acp/tests/wires/dsh-0.0.1-handshake.jsonl"),
        (VendorId::Droid, "core/src/vendors/traces/droid/droid_helper.jsonl"),
        (VendorId::Hermes, "core/src/vendors/traces/hermes/hermes_attachments.jsonl"),
        (VendorId::Antigravity, "core/src/vendors/traces/antigravity/antigravity_helper.jsonl"),
        (VendorId::Devin, "core/src/vendors/traces/devin/devin_helper.jsonl"),
    ];

    /// The answer to `initialize` and the answer to `session/new` that a recorded file holds, each null where it holds none. A file is either the plain lines that the agent sent or
    /// the wrapped lines of a recorded handshake (`{"t": .., "d": .., "line": "<what was sent>"}`).
    pub fn start_of(file: &str) -> (Value, Value) {
        let text = std::fs::read_to_string(crate::testkit::tree::root().join(file)).unwrap_or_else(|why| panic!("{file}: {why}"));
        let (mut init, mut session) = (Value::Null, Value::Null);
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let Ok(value) = serde_json::from_str::<Value>(&line.replace("<removed>", "null")) else { continue };
            let sent = match value.get("line").and_then(Value::as_str) {
                Some(inner) => match serde_json::from_str::<Value>(&inner.replace("<removed>", "null")) {
                    Ok(inner) => inner,
                    Err(_) => continue,
                },
                None => value,
            };
            let Some(result) = sent.get("result") else { continue };
            if result.get("agentCapabilities").is_some() && init.is_null() {
                init = result.clone();
            }
            let lists = result.get("modes").is_some() || result.get("models").is_some() || result.get("configOptions").is_some();
            if result.get("sessionId").is_some() && lists && session.is_null() {
                session = result.clone();
            }
        }
        (init, session)
    }

    fn listed(settings: &[Setting], which: Which) -> bool {
        let mut run = Run::of_card(None);
        run.at_settings(settings);
        run.get(which).is_yes()
    }

    #[test]
    fn every_column_has_its_own_name_and_every_agent_a_row() {
        let keys: HashSet<&str> = Which::ALL.iter().map(|which| which.key()).collect();
        assert_eq!(keys.len(), Which::ALL.len(), "two columns have one name");
        for id in VendorId::ALL {
            assert!(!of(id).is_empty(), "{}: its row lists nothing", id.spec().display_name);
        }
    }

    #[test]
    fn a_row_lists_each_cell_once_and_never_an_unknown_one() {
        for id in VendorId::ALL {
            let mut seen = HashSet::new();
            for (which, cap) in of(id) {
                assert!(seen.insert(*which), "{}: {} is listed twice", id.spec().display_name, which.key());
                assert_ne!(*cap, Cap::Unknown, "{}: {} is `Unknown`, which a row leaves out", id.spec().display_name, which.key());
            }
        }
    }

    #[test]
    fn a_cell_says_what_shows_it_in_the_words_the_table_allows_and_names_no_tool_of_ours() {
        for id in VendorId::ALL {
            for (which, cap) in of(id) {
                let name = format!("{} {}", id.spec().display_name, which.key());
                match cap {
                    Cap::Yes(why) => assert!(
                        why.starts_with("proved: ") || why.starts_with("the agent says so in `initialize`") || why.starts_with("the agent says so in `session/new`"),
                        "{name}: {why}"
                    ),
                    Cap::No(why) => assert!(why.starts_with("the agent says so"), "{name}: {why}"),
                    Cap::Unknown => unreachable!("{name}"),
                }
                let words = cap.to_string();
                assert!(!words.contains(".par") && !words.contains("AGENTS"), "{name}: {words}");
            }
        }
    }

    /// What stands between a pair of backticks, alone. A note names a file or a test in that form, so that the lint of the program's words (`words_insiders_tests`) leaves the name of a
    /// recorded file alone and does not read `wires` or `handshake` in it as a word of the window.
    fn in_ticks(word: &str) -> Option<&str> {
        word.strip_prefix('`')?.strip_suffix('`')
    }

    /// The words that follow `label` in `text`, each up to the next space, `;`, `,` or `)`, where the label stands at the head of a word or of a bracket.
    fn after<'a>(text: &'a str, label: &str) -> Vec<&'a str> {
        let mut found = Vec::new();
        let mut from = 0;
        while let Some(at) = text[from..].find(label) {
            let start = from + at;
            let word_at = start + label.len();
            let end = text[word_at..].find([' ', ';', ',', ')']).map_or(text.len(), |n| word_at + n);
            if start == 0 || text[..start].ends_with([' ', '(']) {
                found.push(&text[word_at..end]);
            }
            from = end.max(word_at);
        }
        found
    }

    /// The file and the name of the test that `acp::tests::NAME::a_test` names, as the tests of this crate are laid out.
    fn file_of_test(path: &str) -> Option<(String, Option<&str>)> {
        let parts: Vec<&str> = path.split("::").collect();
        // The replays of the recorded wires are one file each, and the word after it is the test; the tests of this file are named by their module path.
        match parts.as_slice() {
            ["acp", "trace_tests", name] => return Some(("core/src/acp/trace_tests.rs".to_string(), Some(*name))),
            ["acp", "trace_cells_tests", name] => return Some(("core/src/acp/trace_cells_tests.rs".to_string(), Some(*name))),
            ["vendors", "thread_caps", "tests", name] => return Some(("core/src/vendors/thread_caps.rs".to_string(), Some(*name))),
            _ => {}
        }
        let (dir, rest): (&str, &[&str]) = match parts.as_slice() {
            ["acp", "tests", "dsh_sdk_wired", rest @ ..] => ("core/src/acp/tests/dsh_sdk_wired", rest),
            ["acp", "dsh_sdk", "tests", rest @ ..] => ("core/src/acp/dsh_sdk/tests", rest),
            ["acp", "tests", rest @ ..] => ("core/src/acp/tests", rest),
            ["chat_ui", "window_tests", rest @ ..] => ("src/chat_ui/window_tests", rest),
            ["chat_ui", "ask_card", rest @ ..] => ("src/chat_ui/ask_card", rest),
            _ => return None,
        };
        let module = rest.first()?;
        Some((format!("{dir}/{module}.rs"), rest.get(1).copied()))
    }

    #[test]
    fn what_a_cell_names_is_in_the_repository() {
        let root = crate::testkit::tree::root();
        for id in VendorId::ALL {
            for (which, cap) in of(id) {
                let (Cap::Yes(why) | Cap::No(why)) = cap else { continue };
                let name = format!("{} {}", id.spec().display_name, which.key());
                for file in after(why, "capture ") {
                    let file = in_ticks(file).unwrap_or_else(|| panic!("{name}: the capture {file} is not between backticks"));
                    assert!(root.join(file).is_file(), "{name}: the capture {file} is not there");
                }
                for path in after(why, "test ") {
                    let path = in_ticks(path).unwrap_or_else(|| panic!("{name}: the test {path} is not between backticks"));
                    let (file, test) = file_of_test(path).unwrap_or_else(|| panic!("{name}: {path} is no place that this table knows"));
                    let text = std::fs::read_to_string(root.join(&file)).unwrap_or_else(|why| panic!("{name}: {file}: {why}"));
                    if let Some(test) = test {
                        assert!(text.contains(&format!("fn {test}")), "{name}: {file} has no test {test}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_card_says_what_the_recorded_start_of_its_agent_says() {
        for (id, file) in STARTS {
            let name = id.spec().display_name;
            let (init, session) = start_of(file);
            assert!(!init.is_null(), "{name}: {file} holds no answer to initialize");
            let card = of(id);
            let mut run = Run::of_card(Some(id));
            run.at_initialize(&init);
            // What the agent said it does and does not, at the start: a card that says the other is wrong or the agent has changed.
            for which in [Which::Resume, Which::Images] {
                let said = run.get(which);
                match cell(card, which) {
                    Cap::Yes(_) => assert!(said.is_yes(), "{name}: the card says {} is a yes and {file} says {said}", which.key()),
                    Cap::No(_) => assert!(!said.is_yes(), "{name}: the card says {} is a no and {file} says {said}", which.key()),
                    Cap::Unknown => {}
                }
            }
            // What it listed when its session began.
            assert!(!session.is_null(), "{name}: {file} holds no answer to session/new that lists modes, models or options");
            let settings = fixtures::learned(&session);
            for which in [Which::Model, Which::Effort] {
                match cell(card, which) {
                    Cap::Yes(_) => assert!(listed(&settings, which), "{name}: the card says {} is a yes and the start lists none", which.key()),
                    Cap::No(_) => assert!(!listed(&settings, which), "{name}: the card says {} is a no and the start lists one", which.key()),
                    Cap::Unknown => {}
                }
            }
            // omp over its own protocol and dsh over its own protocol have their plan mode outside the start that is recorded: the card says the one that the Thread runs over.
            if !matches!(id, VendorId::Omp | VendorId::Dsh) {
                match cell(card, Which::PlanEnter) {
                    Cap::Yes(_) => assert!(listed(&settings, Which::PlanEnter), "{name}: the card says plan_enter is a yes and the start lists no mode that plans"),
                    Cap::No(_) => assert!(!listed(&settings, Which::PlanEnter), "{name}: the card says plan_enter is a no and the start lists a mode that plans"),
                    Cap::Unknown => {}
                }
            }
        }
    }

    #[test]
    fn what_the_agent_says_at_its_start_wins_over_its_card() {
        // The card of omp says no mode that plans, for the Thread runs over its own protocol; over `omp acp` it lists one, and then the Thread draws it.
        let (init, session) = start_of("core/src/acp/tests/wires/omp-18.13.3-acp-handshake.jsonl");
        let mut run = Run::of_card(Some(VendorId::Omp));
        assert!(run.get(Which::PlanEnter).is_no());
        run.at_initialize(&init);
        run.at_settings(&fixtures::learned(&session));
        assert!(run.get(Which::PlanEnter).is_yes() && run.draws(Which::PlanEnter), "{}", run.get(Which::PlanEnter));
        // An agent that says in its start that it cannot go back to a session or take a picture cannot, whatever its card says.
        let mut run = Run::of_card(Some(VendorId::Claude));
        assert!(run.get(Which::Resume).is_yes() && run.get(Which::Images).is_yes());
        run.at_initialize(&json!({"agentCapabilities": {"promptCapabilities": {"image": false}}}));
        assert!(run.get(Which::Resume).is_no() && run.get(Which::Images).is_no());
        assert!(!run.draws(Which::Images));
    }

    #[test]
    fn a_refusal_is_learned_once_and_stays_for_the_run() {
        let mut run = Run::of_card(Some(VendorId::Gemini));
        assert!(run.draws(Which::Model));
        assert!(run.learn_no(Which::Model), "the first refusal is the one that is said");
        assert!(!run.learn_no(Which::Model), "it is said once");
        assert!(!run.draws(Which::Model));
        // What the agent lists later does not take it back in this run. The list is Gemini's own start, which holds a model and no level of effort: a list that named an effort would be
        // the agent speaking and would win over the card's no (`what_the_agent_says_at_its_start_wins_over_its_card`), which is not what the last two lines are about.
        run.at_settings(&fixtures::learned(&fixtures::gemini()));
        assert!(!run.draws(Which::Model));
        // A cell that was a no from the start was never drawn, so there is nothing to learn of it.
        assert!(run.get(Which::Effort).is_no());
        assert!(!run.learn_no(Which::Effort));
    }

    #[test]
    fn a_program_that_no_card_names_has_every_control_it_reports_drawn() {
        let run = Run::of_card(None);
        for which in Which::ALL {
            assert_eq!(run.get(which), Cap::Unknown, "{}", which.key());
            assert!(run.draws(which), "{}", which.key());
        }
    }

    #[test]
    fn a_change_is_one_of_the_columns_only_where_the_table_has_one() {
        let claude = fixtures::learned(&fixtures::claude_code());
        let setting = |id: &str| claude.iter().find(|setting| setting.id == id).unwrap_or_else(|| panic!("no setting {id}"));
        assert_eq!(Which::of_change(setting("model"), "anything"), Some(Which::Model));
        assert_eq!(Which::of_change(setting("effort"), "high"), Some(Which::Effort));
        assert_eq!(Which::of_change(setting("mode"), "plan"), Some(Which::PlanEnter));
        assert_eq!(Which::of_change(setting("mode"), "default"), None, "a mode that does not plan is not a column");
        // Droid's own word for the mode that plans.
        let droid = fixtures::learned(&fixtures::droid());
        let level = droid.iter().find(|setting| setting.id == "autonomy_level").expect("Droid's autonomy level");
        assert_eq!(Which::of_change(level, "spec"), Some(Which::PlanEnter));
        assert_eq!(Which::of_change(level, "auto-low"), None);
    }

    #[test]
    fn a_refused_model_is_left_out_of_what_a_window_is_told_and_a_mode_that_plans_loses_only_the_plan() {
        let claude = fixtures::learned(&fixtures::claude_code());
        let mut run = Run::of_card(Some(VendorId::Claude));
        run.at_settings(&claude);
        assert_eq!(run.drawn(&claude), claude, "nothing the agent listed is left out while nothing was refused");
        assert!(run.learn_no(Which::Model));
        let shown = run.drawn(&claude);
        assert!(shown.iter().all(|setting| !is_model(setting)), "{shown:?}");
        assert_eq!(shown.len() + 1, claude.len(), "only the model went");
        // Said not to plan: the choice of the plan goes, the other modes stay.
        assert!(run.learn_no(Which::PlanEnter));
        let mode = run.drawn(&claude).into_iter().find(is_mode).expect("a mode that still has something to choose");
        assert!(mode.choices.iter().all(|choice| !is_plan_word(&choice.value)), "{mode:?}");
        assert!(mode.choices.len() > 1, "{mode:?}");
    }

    #[test]
    fn a_cell_is_worded_as_the_notes_word_it() {
        assert_eq!(Cap::Unknown.to_string(), "unknown");
        assert_eq!(Cap::No("the agent says so").to_string(), "no (the agent says so)");
        assert_eq!(Cap::Yes("proved: test x").to_string(), "yes (proved: test x)");
    }
}

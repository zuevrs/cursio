//! What an agent can ask of the person, card by card: one row for each card of the registry (`VendorId::ALL`), one cell for each kind of ask that a Thread draws. A cell says one of four
//! things, and a test fails for a cell that says none of them:
//!
//! - `tested`: the card's agent is known to send it, and a test gives the engine the card's own shape of it. The tests are named, and each name is looked up in the tree.
//! - `untested`: the agent is known to send it and no test has the card's own shape of it. The reason is in words, and it names the file.
//! - `never`: the agent does not send it. The place that says so is named, and the words of it are read again here, so that a change of that place is found and the cell is looked at.
//! - `not seen`: nothing in the program says that the agent sends it and nothing says that it does not. Most cells are here, for few asks of any card were recorded on a wire
//!   (`src/acp/tests/wires/README.md`; the forms that Devin and OpenCode sent are replayed by `recorded_questions.rs`): what a test gives the engine is mostly an ask as the code of the adapter or a page of
//!   the agent words it, and not an ask that was heard.
//!
//! The tests do not say that the cells are alike across cards: they are not meant to be. They say that no card is without a row, that every cell says what it stands on, that what the cards
//! themselves say of asking (`lacks_question_tool`, `rpc_ui`, `elicit_other_suffix`) agrees with the cells, and that the cells that are not seen and the ones that are untested only go down.
//! The table is printed as markdown (`cargo test ask_kinds_by_card -- --nocapture`) and written to the file that `ASK_TABLE_OUT` names where that variable is set.

use crate::testkit::sources::rust_files;
use crate::vendors::VendorId;
use std::fmt::Write as _;

/// The kinds of ask: the columns of the table, in this order (`KINDS`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    /// A call of a tool that wants to be let (`session/request_permission`).
    Permission,
    /// A tool of the agent that asks the person something (Claude Code's `AskUserQuestion`, Codex's `request_user_input`, omp's `ask`, `cursor/ask_question`), or Cursio's own tool where
    /// the card has none.
    QuestionTool,
    /// A plan that is shown with the choice of what to do with it.
    Plan,
    /// A field of a form that is one of these.
    OneOf,
    /// A field of a form that is some of these.
    ManyOf,
    /// A field of a form that is a yes or a no.
    YesNo,
    /// A field of a form that is a line of the person's own words.
    Text,
    /// A field of a form that is a number.
    Number,
    /// A link that the agent asks to be opened (`elicitation/create` of the mode `url`).
    Link,
    /// A line that hides what is typed.
    Secret,
}

const KINDS: [Ask; 10] = [Ask::Permission, Ask::QuestionTool, Ask::Plan, Ask::OneOf, Ask::ManyOf, Ask::YesNo, Ask::Text, Ask::Number, Ask::Link, Ask::Secret];

impl Ask {
    fn head(self) -> &'static str {
        match self {
            Ask::Permission => "permission",
            Ask::QuestionTool => "question tool",
            Ask::Plan => "plan",
            Ask::OneOf => "one of",
            Ask::ManyOf => "many of",
            Ask::YesNo => "yes or no",
            Ask::Text => "text",
            Ask::Number => "number",
            Ask::Link => "link",
            Ask::Secret => "secret",
        }
    }
}

/// A test: the file it is in and its name.
type Test = (&'static str, &'static str);

/// What one card says of one kind of ask.
enum Cell {
    /// Known to be sent, and shown by these tests, with how it comes where that is not plain.
    Tested(&'static [Test], &'static str),
    /// Known to be sent and not shown by a test with the card's own shape: why.
    Untested(&'static str),
    /// Not sent: why, and the place that says it with the words of that place that are looked for there.
    Never { why: &'static str, file: &'static str, words: &'static str },
    /// Nothing says either way. The note says what is known around it, or nothing.
    NotSeen(&'static str),
}

const fn tested(tests: &'static [Test]) -> Cell {
    Cell::Tested(tests, "")
}

const fn tested_by(tests: &'static [Test], how: &'static str) -> Cell {
    Cell::Tested(tests, how)
}

const fn never(why: &'static str, file: &'static str, words: &'static str) -> Cell {
    Cell::Never { why, file, words }
}

const fn unseen() -> Cell {
    Cell::NotSeen("")
}

const fn unseen_but(note: &'static str) -> Cell {
    Cell::NotSeen(note)
}

/// One card: its cells, in the order of `KINDS`.
struct Row {
    card: VendorId,
    cells: [Cell; 10],
}

const ASK_PATHS: &str = "core/src/acp/tests/ask_paths.rs";
const ASK_CELLS: &str = "core/src/acp/tests/ask_cells.rs";
const ASKS_OF_THE_ENGINE: &str = "core/src/acp/tests/asks.rs";
const PLAN_BODY: &str = "core/src/acp/tests/plan_body.rs";
const DIALECTS: &str = "core/src/acp/tests/dialects.rs";
const OMP_FORM_KINDS: &str = "core/src/acp/tests/omp_form_kinds.rs";
const OMP_FORM_DECK: &str = "core/src/acp/tests/omp_form_deck.rs";
const OMP_MULTI: &str = "core/src/acp/tests/omp_multi_select_tests.rs";
const OMP_UI: &str = "core/src/acp/tests/omp_rpc_ui_dialogs.rs";
const TOOL_ASK: &str = "core/src/acp/tests/tool_ask.rs";
const TOOL_LISTS: &str = "core/src/acp/tests/tool_lists.rs";
const SECRET_REQUEST: &str = "core/src/acp/tests/secret_request.rs";
const DOORS: &str = "core/src/acp/tests/doors.rs";
const OPENCODE_ASKS: &str = "core/src/acp/tests/opencode_asks.rs";
const GEMINI_ASKS: &str = "core/src/acp/tests/gemini_question_tool.rs";
const HERMES_ASKS: &str = "core/src/acp/tests/hermes_question_tool.rs";
const RECORDED_FORMS: &str = "core/src/acp/tests/recorded_questions.rs";

const CLAUDE_ONE: &[Test] = &[(ASK_CELLS, "claude_code_asks_one_question_and_the_card_has_all_of_it_and_not_only_its_label")];
const CLAUDE_FOUR: &[Test] = &[(ASK_CELLS, "claude_code_asks_four_questions_and_the_card_has_the_words_of_each_when_it_comes_to_it")];
const CLAUDE_OWN_WORDS: &[Test] = &[(ASK_CELLS, "claude_code_is_answered_with_the_labels_it_listed_and_the_words_in_the_field_it_made_for_them")];
const CODEX_PLAN_MODE: &[Test] = &[(ASK_CELLS, "codex_asks_in_its_plan_mode_and_the_card_has_each_question_its_rows_and_a_line_of_its_own")];
const CODEX_BOTH_WAYS: &[Test] = &[
    (ASK_CELLS, "codex_asks_in_its_plan_mode_and_the_card_has_each_question_its_rows_and_a_line_of_its_own"),
    (DOORS, "codexs_own_question_and_ours_are_two_cards_one_after_the_other_and_a_question_is_one_card_whichever_tool_carried_it"),
];
const CURSIOS_TOOL_ONE: &[Test] = &[(TOOL_ASK, "a_call_of_the_tool_is_the_card_that_other_agents_questions_are_and_its_answer_goes_to_the_call")];
const CURSIOS_TOOL_ONE_AND_LIST: &[Test] = &[
    (TOOL_ASK, "a_call_of_the_tool_is_the_card_that_other_agents_questions_are_and_its_answer_goes_to_the_call"),
    (TOOL_LISTS, "the_question_tool_and_the_secret_tool_are_in_the_list_of_dsh_codex_cursor_opencode_gemini_and_hermes_and_in_no_other_and_the_rest_of_each_list_is_the_same"),
];
const CURSIOS_TOOL_SET: &[Test] = &[(TOOL_ASK, "a_set_of_questions_is_paged_and_answered_as_one_set_with_the_persons_own_words")];
const OMP_ASKS: &[Test] = &[
    (ASK_CELLS, "omp_asks_in_its_rpc_ui_mode_and_the_card_has_the_questions_and_omp_is_answered_in_its_own_frame"),
    (OMP_UI, "a_question_that_omp_asks_is_a_card_in_the_thread_and_the_choice_reaches_omp_as_answers_with_the_label"),
];
const OMP_TICKS: &[Test] = &[(OMP_MULTI, "the_form_is_an_ask_question_of_many_with_the_ticks_it_has_and_a_line_for_words_only_where_omp_has_a_row_for_them")];
const OMP_CONFIRMS: &[Test] = &[
    (OMP_FORM_KINDS, "a_yes_or_no_begins_on_the_answer_that_the_agent_recommends"),
    (ASKS_OF_THE_ENGINE, "a_confirmation_is_a_yes_or_a_no_and_a_line_is_written"),
    (OMP_FORM_DECK, "a_deck_is_asked_one_card_after_another_and_omp_is_sent_a_boolean_for_each_card_that_was_answered"),
];
const OMP_LINE: &[Test] = &[(OMP_FORM_KINDS, "a_line_of_text_that_has_more_or_fewer_letters_than_the_agent_said_is_asked_again_and_the_words_are_not_in_the_note")];
const PI_DIALOG: &[Test] = &[(DIALECTS, "opencode_apply_patch_files_diff_task_subagent_and_pi_startup_notify_and_extension_ui_work")];
const CURSOR_QUESTIONS: &[Test] = &[(DIALECTS, "cursors_questions_are_asked_one_after_the_other_and_answered_together")];
/// Cursor asks with its own questions when its adapter sends them, and, where its card says it has no question tool of its own (`lacks_question_tool`), with Cursio's, at the address that `--tools all` gives it.
const CURSOR_BOTH_WAYS: &[Test] = &[
    (DIALECTS, "cursors_questions_are_asked_one_after_the_other_and_answered_together"),
    (TOOL_ASK, "a_call_of_the_tool_is_the_card_that_other_agents_questions_are_and_its_answer_goes_to_the_call"),
    (TOOL_LISTS, "the_question_tool_and_the_secret_tool_are_in_the_list_of_dsh_codex_cursor_opencode_gemini_and_hermes_and_in_no_other_and_the_rest_of_each_list_is_the_same"),
    (TOOL_LISTS, "cursor_reaches_every_tool_of_its_level_through_the_address_and_the_two_that_ask_the_person_come_last"),
];
const CURSOR_TICKS: &[Test] = &[(DIALECTS, "cursor_ask_question_supports_multi_select_title_step_and_todo_merge_and_raw_output_summaries")];
const CURSOR_OWN_WORDS: &[Test] = &[(DIALECTS, "a_question_of_cursor_has_the_row_for_words_of_the_users_own_and_what_is_written_goes_as_freeform_text")];

/// The forms that Devin and OpenCode really sent, given to the engine as they came, with the choice that was recorded answered: what goes back is what the recording says went back.
const RECORDED_QUESTIONS: &[Test] = &[(RECORDED_FORMS, "every_recorded_question_of_devin_and_opencode_is_shown_with_its_choices_and_answered_as_it_was")];

/// The form that Droid really sent, a choice and a line beside it, asked a field after the other and answered as the recording says it was (`recorded_questions.rs`).
const RECORDED_DROID: &[Test] = &[(RECORDED_FORMS, "the_recorded_question_of_droid_is_asked_the_choice_first_and_the_line_beside_it_next_and_answered_as_it_was")];

/// OpenCode 1 asks with Cursio's tool at the address its card gives it (b4733): its own question tool is switched off for `opencode acp`, because ACP cannot answer it. OpenCode 2 asks with a form of
/// its own (`asks_by_itself`), which is replayed from what it sent.
const OPENCODE_TOOL: &[Test] = &[
    (OPENCODE_ASKS, "a_question_that_opencode_asks_with_cursios_tool_is_a_card_and_its_answer_is_the_result_of_its_call"),
    (TOOL_ASK, "a_call_of_the_tool_is_the_card_that_other_agents_questions_are_and_its_answer_goes_to_the_call"),
    (TOOL_LISTS, "the_question_tool_and_the_secret_tool_are_in_the_list_of_dsh_codex_cursor_opencode_gemini_and_hermes_and_in_no_other_and_the_rest_of_each_list_is_the_same"),
    (RECORDED_FORMS, "every_recorded_question_of_devin_and_opencode_is_shown_with_its_choices_and_answered_as_it_was"),
];
const OPENCODE_ONE: &[Test] = &[
    (TOOL_ASK, "a_call_of_the_tool_is_the_card_that_other_agents_questions_are_and_its_answer_goes_to_the_call"),
    (RECORDED_FORMS, "every_recorded_question_of_devin_and_opencode_is_shown_with_its_choices_and_answered_as_it_was"),
];

/// Gemini CLI asks with Cursio's tool at the address its card gives it (2026-12-06): a real run said that it has no question tool of its own, in every mode, and its `initialize` says that it takes an address.
const GEMINI_TOOL: &[Test] = &[
    (GEMINI_ASKS, "a_question_that_gemini_asks_with_cursios_tool_is_a_card_and_its_answer_is_the_result_of_its_call"),
    (TOOL_ASK, "a_call_of_the_tool_is_the_card_that_other_agents_questions_are_and_its_answer_goes_to_the_call"),
    (TOOL_LISTS, "the_question_tool_and_the_secret_tool_are_in_the_list_of_dsh_codex_cursor_opencode_gemini_and_hermes_and_in_no_other_and_the_rest_of_each_list_is_the_same"),
];

/// Hermes Agent asks with Cursio's tool at the address its card gives it: a real run searched its tools twice, found no question tool among its 24 and asked in plain text, and a real `session/new` that named a
/// server at an address was taken though its `initialize` says no `mcpCapabilities`, so its card says the address itself (`takes_an_address_unsaid`).
const HERMES_TOOL: &[Test] = &[
    (HERMES_ASKS, "a_question_that_hermes_asks_with_cursios_tool_is_a_card_and_its_answer_is_the_result_of_its_call"),
    (TOOL_ASK, "a_call_of_the_tool_is_the_card_that_other_agents_questions_are_and_its_answer_goes_to_the_call"),
    (TOOL_LISTS, "the_question_tool_and_the_secret_tool_are_in_the_list_of_dsh_codex_cursor_opencode_gemini_and_hermes_and_in_no_other_and_the_rest_of_each_list_is_the_same"),
];

/// The rows, one for each card of `VendorId::ALL`.
static ROWS: [Row; 13] = [
    Row {
        card: VendorId::Claude,
        cells: [
            tested(&[(ASK_PATHS, "claude_code_says_which_file_it_asks_to_read_write_and_edit")]),
            tested(CLAUDE_ONE),
            tested(&[(PLAN_BODY, "a_plan_that_claude_asks_to_approve_reaches_the_window_whole_as_written")]),
            tested(CLAUDE_ONE),
            tested(CLAUDE_FOUR),
            unseen_but("what the adapter makes of `AskUserQuestion` has choices and a line of words, and no yes or no field of its own"),
            tested(CLAUDE_OWN_WORDS),
            unseen(),
            unseen(),
            unseen(),
        ],
    },
    Row {
        card: VendorId::Codex,
        cells: [
            tested(&[(ASK_PATHS, "codex_says_which_file_it_asks_to_edit_and_to_delete")]),
            tested_by(CODEX_BOTH_WAYS, "its own `request_user_input` in the Plan mode, Cursio's tool in every other"),
            tested(&[(PLAN_BODY, "the_plan_that_codex_asks_to_implement_is_read_from_its_raw_input_and_the_card_has_it_once")]),
            tested(CODEX_PLAN_MODE),
            tested_by(CURSIOS_TOOL_SET, "by Cursio's tool; the form of its own has no field of many"),
            unseen(),
            tested(CODEX_PLAN_MODE),
            unseen(),
            unseen(),
            Cell::Untested(
                "Cursio's `request_secret` is in its tool list (tool_lists.rs) and every test of the hidden line runs on a Thread of dsh (secret_request.rs); the line that the Codex adapter \
                 flags as secret (`_meta.codex.isSecret`, the fixture of ask_cells.rs) is not read by `flagged_secret` (src/elicit.rs)",
            ),
        ],
    },
    Row {
        card: VendorId::Omp,
        cells: [
            tested(&[(ASK_PATHS, "omp_says_which_file_it_asks_to_read_and_to_edit")]),
            tested(OMP_ASKS),
            unseen_but("its plan is a mode that the bridge does not set over rpc (omp_plan_is_no_prompt.rs), and no ask to leave it was seen"),
            tested(OMP_ASKS),
            tested(OMP_TICKS),
            tested_by(OMP_CONFIRMS, "a confirmation, and a card of a `<booldeck>` (two rows worded by the deck, left alone to skip it)"),
            tested(OMP_LINE),
            unseen_but("omp_form_kinds.rs holds a number to its bounds, but omp is not seen to send one: its dialogs are a choice, some choices, a confirmation and a line"),
            unseen(),
            unseen(),
        ],
    },
    Row {
        card: VendorId::Pi,
        cells: [
            never("pi has no approval step: it runs a tool call without asking", "core/src/vendors/pi.rs", "has no approval step"),
            tested_by(PI_DIALOG, "a dialog of an extension, asked as a permission named `pi-ui-*`"),
            // The quote is the part that stays on one line of the comment in pi.rs: the words before it wrap onto the line above, and a quote that crosses a line is never found.
            never("pi skips plan mode, as its own readme says", "core/src/vendors/pi.rs", "sub-agents and plan mode"),
            tested_by(PI_DIALOG, "the select dialog"),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
        ],
    },
    Row {
        card: VendorId::Cursor,
        cells: [
            tested(&[(ASK_PATHS, "cursor_agent_says_which_file_it_asks_to_read_edit_and_delete")]),
            tested_by(CURSOR_BOTH_WAYS, "its own `AskQuestion` is not in its ACP toolset, so Cursio's tool at the address of `--tools all` is the way (src/vendors/cursor.rs)"),
            tested(&[(DIALECTS, "cursors_plan_is_shown_and_accepted_or_not")]),
            tested(CURSOR_QUESTIONS),
            tested(CURSOR_TICKS),
            unseen(),
            tested(CURSOR_OWN_WORDS),
            unseen(),
            unseen(),
            unseen(),
        ],
    },
    Row {
        card: VendorId::OpenCode,
        cells: [
            tested(&[(ASK_PATHS, "opencode_says_which_file_it_asks_to_read_and_to_edit")]),
            tested_by(OPENCODE_TOOL, "on the 1 line Cursio's own tool at the address its card gives it, its own question tool being switched off for `opencode acp`, and on the 2 line a form of its own (src/vendors/opencode.rs)"),
            unseen_but("its plan agent is a mode, and no ask that ends it was seen"),
            tested_by(OPENCODE_ONE, "by Cursio's tool on the 1 line, and by the form of its own on the 2 line"),
            tested_by(CURSIOS_TOOL_SET, "by Cursio's tool"),
            unseen(),
            tested_by(CURSIOS_TOOL_SET, "by Cursio's tool"),
            unseen(),
            unseen(),
            unseen(),
        ],
    },
    Row {
        card: VendorId::Gemini,
        cells: [
            tested(&[("core/src/acp/tests/gemini_dialect.rs", "a_thread_of_gemini_takes_its_state_and_its_asks_from_acp_alone_and_waits_for_no_hook")]),
            // Mended to the new fact (2026-12-06): a real run said that it has no question tool of its own, so Cursio gives it its own at the address of the Thread (four cells that were not seen go to tested: 83 - 4).
            tested_by(GEMINI_TOOL, "Cursio's own tool at the address its card gives it: a real Gemini CLI said that it has no question tool of its own in any mode (src/vendors/gemini.rs)"),
            unseen_but("its mode `plan` is a mode, listed where its plan mode is on (src/vendors/gemini.rs), and no plan ask was seen"),
            tested_by(CURSIOS_TOOL_ONE, "by Cursio's tool"),
            tested_by(CURSIOS_TOOL_SET, "by Cursio's tool"),
            unseen(),
            tested_by(CURSIOS_TOOL_SET, "by Cursio's tool"),
            unseen(),
            unseen(),
            unseen(),
        ],
    },
    Row {
        card: VendorId::Grok,
        cells: [
            tested(&[("core/src/acp/tests/grok_dialect.rs", "a_thread_of_grok_asks_with_the_four_options_of_its_record_and_answers_by_the_one_that_is_chosen")]),
            unseen_but("the events of its screen name a kind `question`, `input` or `elicit` (src/vendors/grok.rs), and no ask of that kind over ACP was seen"),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
        ],
    },
    Row {
        card: VendorId::Dsh,
        cells: [
            unseen_but("the events of its screen say that it stops for an approval, and no permission ask of dsh over ACP was seen"),
            tested_by(CURSIOS_TOOL_ONE_AND_LIST, "Cursio's own tool: its ACP profile has none (src/vendors/dsh.rs)"),
            unseen_but("its one known fact is a read-only `plan` mode (src/vendors/dsh.rs), and no plan ask was seen"),
            tested_by(CURSIOS_TOOL_ONE, "by Cursio's tool"),
            tested_by(CURSIOS_TOOL_SET, "by Cursio's tool"),
            unseen(),
            tested_by(CURSIOS_TOOL_SET, "by Cursio's tool"),
            unseen(),
            unseen(),
            tested_by(&[(SECRET_REQUEST, "the_values_typed_in_the_hidden_lines_are_written_to_the_dotenv_file_and_are_in_nothing_else")], "by Cursio's tool `request_secret`"),
        ],
    },
    Row {
        card: VendorId::Droid,
        cells: [
            tested(&[("core/src/acp/tests/droid_dialect.rs", "an_ask_of_droid_is_worded_by_its_options_and_the_choice_goes_back_as_the_id_of_the_option_that_was_chosen")]),
            tested_by(RECORDED_DROID, "its own `droid.ask_user`, which arrives as a form by `elicitation/create`, a choice with a line beside it (a real run of 1.25.0)"),
            unseen_but("it starts in a spec mode where it plans before it executes (src/vendors/droid.rs), and no plan ask was seen"),
            tested(RECORDED_DROID),
            unseen(),
            unseen(),
            tested_by(RECORDED_DROID, "the line beside the choice, which Droid asks as a field of its own"),
            unseen(),
            // The one link that was ever seen asked for by a card's agent: the owner's own sign-in to Droid.
            tested_by(
                &[(ASKS_OF_THE_ENGINE, "a_link_that_the_agent_asks_to_open_is_shown_and_opened_when_the_user_says_yes_and_not_before")],
                "seen by the owner on 2026-11-20: its `device-pairing` login asked to open a link and the Thread showed `Open auth.factory.ai in your browser?`; the test gives the engine the standard frame of a link and not one recorded from Droid",
            ),
            unseen(),
        ],
    },
    Row {
        card: VendorId::Hermes,
        cells: [
            tested(&[("core/src/acp/tests/hermes_wire.rs", "a_change_that_hermes_asks_about_is_asked_in_the_window_and_the_answer_goes_back_as_the_option_that_was_chosen")]),
            // Mended to the new fact (its question tool): a real run found no question tool of its own and its card says the address that its `initialize` does not, so Cursio gives it its own at the address of
            // the Thread (four cells that were not seen go to tested, as Gemini CLI's did: 79 - 4).
            tested_by(HERMES_TOOL, "Cursio's own tool at the address its card gives it: a real Hermes Agent found no question tool of its own among its 24 (src/vendors/hermes.rs)"),
            unseen(),
            tested_by(CURSIOS_TOOL_ONE, "by Cursio's tool"),
            tested_by(CURSIOS_TOOL_SET, "by Cursio's tool"),
            unseen(),
            tested_by(CURSIOS_TOOL_SET, "by Cursio's tool"),
            unseen(),
            unseen(),
            unseen(),
        ],
    },
    Row {
        card: VendorId::Antigravity,
        cells: [
            tested(&[("core/src/acp/tests/antigravity.rs", "a_command_that_asks_leave_is_a_card_of_its_three_offers_and_the_choice_is_answered_by_its_id")]),
            unseen(),
            never(
                "a turn of its plan mode is a plan that comes whole as words, and nothing is asked",
                "core/src/acp/tests/antigravity.rs",
                "a_turn_in_plan_mode_is_a_plan_that_comes_whole_and_words_and_nothing_is_asked",
            ),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
        ],
    },
    Row {
        card: VendorId::Devin,
        cells: [
            tested(&[("core/src/acp/tests/devin_terminals.rs", "a_stop_in_the_turn_of_a_command_is_the_cancel_of_the_protocol_and_the_agent_ends_its_own_command")]),
            tested_by(RECORDED_QUESTIONS, "its own `ask_user_question`, which arrives as a form by `elicitation/create` (two real runs of 2026-12-11)"),
            unseen(),
            tested(RECORDED_QUESTIONS),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
            unseen(),
        ],
    },
];

/// How many cells say `not seen` at the time of this study, of a hundred and thirty. It only goes DOWN: a cell that is found out takes the number down with it, and a card that is added
/// with a row of cells that nobody has looked at is the reason for a line, and not for a number that goes up.
// Mended to the new fact (b4733): 81 + 2 = 83. OpenCode's yes-or-no and number cells were `never` (its question tool was switched off and nothing else of it asks), and are `not seen` as
// dsh's are now that Cursio's tool is given to it: the tool has no field of either kind, and nobody has seen OpenCode send a form. Its other four `never` cells are tested by that tool.
// Mended to the new fact (2026-12-06): Gemini CLI is given Cursio's tool, so its question-tool, one-of, many-of and text cells are tested and not seen: 83 - 4 = 79.
// Mended to the new fact (its question tool): Hermes Agent is given Cursio's tool too, so its question-tool, one-of, many-of and text cells are tested and not seen: 79 - 4 = 75.
// Mended to the new fact: the forms that Devin really sent are replayed (`recorded_questions.rs`), so its question-tool and one-of cells are tested and not seen: 75 - 2 = 73.
// Mended to the new fact: the form that Droid really sent is replayed too, so its question-tool, one-of and text cells are tested and not seen: 73 - 3 = 70.
const MOST_NOT_SEEN: usize = 70;

/// How many cells say `untested`. The same: it only goes down.
const MOST_UNTESTED: usize = 1;

/// The cards that are not given Cursio's own question tool (their card says `lacks_question_tool: false`, and its words say that "every other card has a way of its own to ask in every
/// mode") and for which no test shows a question tool of their own, with why. A card that gets such a test takes its line out, and a card that is added without one has to add a line.
const NO_WAY_SHOWN: &[(VendorId, &str)] = &[
    (VendorId::Grok, "nothing says how it asks a question over ACP, and none of Cursio's tools is given to it"),
    // Mended to the new fact (its question tool): Hermes Agent is given Cursio's own tool and is off the list (it was the second line).
    (VendorId::Antigravity, "nothing says how it asks a question over ACP, and none of Cursio's tools is given to it"),
    // Mended to the new fact: Droid's and Devin's own tools arrive as forms that were recorded and are replayed (`recorded_questions.rs`), so they are off the list (they were the last two lines).
];

/// The file that a test is in, short: the folder of the engine's tests and the ending are left off.
fn short(file: &str) -> &str {
    file.strip_prefix("core/src/acp/tests/").unwrap_or(file).trim_end_matches(".rs")
}

/// Whether `file` has a `fn` called `name` that begins a line and has a line among the four above it that `says` something of.
fn above_says(file: &str, name: &str, says: impl Fn(&str) -> bool) -> bool {
    let Some(text) = rust_files().get(file) else { return false };
    let needle = format!("fn {name}(");
    text.match_indices(&needle).any(|(at, _)| {
        let line_start = text[..at].rfind('\n').map_or(0, |end| end + 1);
        text[line_start..at].trim().is_empty() && text[..line_start].lines().rev().take(4).any(&says)
    })
}

/// Whether `name` is a test of `file`: a `fn` of that name that begins a line, with the attribute of a test among the lines just above it.
fn is_a_test(file: &str, name: &str) -> bool {
    above_says(file, name, |line| line.contains("#[test]") || line.contains("::test]"))
}

/// Whether the test is kept for Unix alone (`#[cfg(unix)]` just above it): it runs on the Mac, and on Windows it is not there.
fn unix_only(file: &str, name: &str) -> bool {
    above_says(file, name, |line| line.trim() == "#[cfg(unix)]")
}

/// The row of a card, where it has one.
fn row_of(rows: &[Row], card: VendorId) -> Option<&Row> {
    rows.iter().find(|row| row.card == card)
}

/// What is wrong with the table for `cards`: a card with no row or two, a cell that names a test that is not there, a reason with no place in it, a place that does not say what the cell says.
fn problems(rows: &[Row], cards: &[VendorId]) -> Vec<String> {
    let mut found = Vec::new();
    for &id in cards {
        let name = id.spec().display_name;
        let count = rows.iter().filter(|row| row.card == id).count();
        let Some(row) = row_of(rows, id).filter(|_| count == 1) else {
            found.push(format!("{name}: {count} rows in ROWS, and a card has one (a cell for each kind of ask: tested, untested, never or not seen)"));
            continue;
        };
        for (ask, cell) in KINDS.iter().zip(&row.cells) {
            let at = format!("{name} / {}", ask.head());
            match cell {
                Cell::Tested(tests, _) => {
                    if tests.is_empty() {
                        found.push(format!("{at}: says tested and names no test"));
                    }
                    for (file, test) in tests.iter() {
                        if !is_a_test(file, test) {
                            found.push(format!("{at}: names {file}::{test}, which is no test there"));
                        }
                    }
                }
                Cell::Untested(why) => {
                    if why.trim().len() < 20 || !why.contains(".rs") {
                        found.push(format!("{at}: untested, and the reason is no words that name a file"));
                    }
                }
                Cell::Never { why, file, words } => {
                    if why.trim().len() < 20 {
                        found.push(format!("{at}: never, and the reason is no words"));
                    }
                    if !rust_files().get(*file).is_some_and(|text| text.contains(words)) {
                        found.push(format!("{at}: never, and {file} no longer says `{words}`: read the place again and mend the cell"));
                    }
                }
                Cell::NotSeen(_) => {}
            }
        }
    }
    found
}

/// The number of a note (from 1) as the `[n]` that a cell shows, the note put in the list where it is not there yet.
fn mark(notes: &mut Vec<String>, text: String) -> String {
    let at = notes.iter().position(|note| *note == text).unwrap_or_else(|| {
        notes.push(text);
        notes.len() - 1
    });
    format!("[{}]", at + 1)
}

/// The table as markdown, and under it the notes that its cells point to.
fn markdown(rows: &[Row], cards: &[VendorId]) -> String {
    let mut notes: Vec<String> = Vec::new();
    let mut out = String::new();
    let _ = writeln!(out, "| card | {} |", KINDS.iter().map(|ask| ask.head()).collect::<Vec<_>>().join(" | "));
    let _ = writeln!(out, "|{}", "---|".repeat(KINDS.len() + 1));
    for &id in cards {
        let name = id.spec().display_name;
        let Some(row) = row_of(rows, id) else {
            let _ = writeln!(out, "| {name} | no row |{}", " |".repeat(KINDS.len() - 1));
            continue;
        };
        let mut said: Vec<String> = Vec::new();
        for cell in &row.cells {
            said.push(match cell {
                Cell::Tested(tests, how) => {
                    let marks: Vec<String> = tests
                        .iter()
                        .map(|(file, test)| {
                            let mut note = format!("`{}::{test}`", short(file));
                            if unix_only(file, test) {
                                note.push_str(" (a test of Unix only: it is not there on Windows)");
                            }
                            if !how.is_empty() {
                                let _ = write!(note, " ({how})");
                            }
                            mark(&mut notes, note)
                        })
                        .collect();
                    format!("tested {}", marks.join(""))
                }
                Cell::Untested(why) => format!("untested {}", mark(&mut notes, (*why).to_string())),
                Cell::Never { why, file, .. } => format!("never {}", mark(&mut notes, format!("{why} (`{file}`)"))),
                Cell::NotSeen("") => "not seen".to_string(),
                Cell::NotSeen(note) => format!("not seen {}", mark(&mut notes, (*note).to_string())),
            });
        }
        let _ = writeln!(out, "| {name} | {} |", said.join(" | "));
    }
    out.push('\n');
    for (at, note) in notes.iter().enumerate() {
        let _ = writeln!(out, "[{}] {note}", at + 1);
    }
    out
}

fn cell(card: VendorId, ask: Ask) -> &'static Cell {
    &row_of(&ROWS, card).unwrap_or_else(|| panic!("{card:?} has no row")).cells[ask as usize]
}

#[test]
fn every_card_has_a_row_of_asks_and_every_cell_of_it_says_what_it_stands_on() {
    assert!(KINDS.iter().enumerate().all(|(at, ask)| *ask as usize == at), "the kinds are in the order of the cells of a row");
    let found = problems(&ROWS, &VendorId::ALL);
    assert!(found.is_empty(), "the table of what the cards can ask has cells that stand on nothing:\n{}", found.join("\n"));
    let table = markdown(&ROWS, &VendorId::ALL);
    println!("{table}");
    if let Some(place) = std::env::var_os("ASK_TABLE_OUT") {
        std::fs::write(&place, &table).unwrap_or_else(|why| panic!("the table could not be written to {}: {why}", std::path::Path::new(&place).display()));
    }
}

#[test]
fn a_card_that_is_added_without_a_row_of_asks_is_found() {
    crate::testkit::vendors::with_tenth(|| {
        let found = problems(&ROWS, crate::testkit::vendors::all());
        assert!(found.iter().any(|line| line.starts_with("Tenth Agent") && line.contains("0 rows")), "the stand-in card has no row of asks: {found:?}");
    });
}

#[test]
fn a_cell_that_names_a_test_that_is_not_there_or_a_place_that_no_longer_says_it_is_found() {
    assert!(is_a_test(ASK_CELLS, "claude_code_asks_one_question_and_the_card_has_all_of_it_and_not_only_its_label"), "a test of the file is one");
    assert!(!is_a_test(ASK_CELLS, "claude_asks"), "a function of the file that no attribute stands over is no test");
    assert!(!is_a_test("src/acp/tests/no_such_file.rs", "claude_asks"), "a file that is not there has no test");
    // A test that a `#[cfg(unix)]` stands over is said to run on Unix alone, and one that none stands over is not.
    assert!(unix_only("core/src/acp/tests/stop_ends_commands.rs", "a_stop_ends_the_shell_that_the_turn_started_with_what_it_ran_and_leaves_what_ran_before_the_turn"), "this test is for Unix");
    assert!(!unix_only(ASK_CELLS, "claude_code_asks_one_question_and_the_card_has_all_of_it_and_not_only_its_label"), "this test is for every system");
    let mut cells: [Cell; 10] = std::array::from_fn(|_| unseen());
    cells[0] = tested(&[(ASK_PATHS, "no_such_test_in_this_file")]);
    cells[1] = tested(&[("src/acp/tests/no_such_file.rs", "claude_code_says_which_file_it_asks_to_read_write_and_edit")]);
    cells[2] = never("a reason that is long enough to be one", ASK_PATHS, "words that no file of the tree has, 0e1f2a");
    cells[3] = Cell::Untested("a reason with no file in it at all");
    cells[4] = tested(&[]);
    let found = problems(&[Row { card: VendorId::Claude, cells }], &[VendorId::Claude]);
    assert_eq!(found.len(), 5, "a wrong name, a missing file, a place that says nothing of it, a reason with no file and a cell with no test are five: {found:?}");
}

#[test]
fn the_cells_that_are_not_seen_and_the_cells_that_are_untested_only_go_down() {
    let count = |wanted: fn(&Cell) -> bool| ROWS.iter().flat_map(|row| row.cells.iter()).filter(|cell| wanted(cell)).count();
    let (not_seen, untested) = (count(|cell| matches!(cell, Cell::NotSeen(_))), count(|cell| matches!(cell, Cell::Untested(_))));
    assert!(not_seen <= MOST_NOT_SEEN, "{not_seen} cells are not seen and the study found {MOST_NOT_SEEN}: a cell that nobody has looked at is a reason to say so, and a number that goes up is not");
    assert!(not_seen >= MOST_NOT_SEEN, "{not_seen} cells are not seen and MOST_NOT_SEEN says {MOST_NOT_SEEN}: lower it (the cells only go down)");
    assert!(untested <= MOST_UNTESTED, "{untested} cells are untested and the study found {MOST_UNTESTED}: add the test, or say why it cannot be written");
    assert!(untested >= MOST_UNTESTED, "{untested} cells are untested and MOST_UNTESTED says {MOST_UNTESTED}: lower it (the cells only go down)");
}

#[test]
fn what_the_cards_say_of_asking_is_what_the_cells_say() {
    for id in VendorId::ALL {
        let spec = id.spec();
        let who = spec.display_name;
        let question = cell(id, Ask::QuestionTool);
        let tests: &[Test] = if let Cell::Tested(tests, _) = question { tests } else { &[] };
        let by_cursios_tool = tests.iter().any(|(file, _)| *file == TOOL_ASK || *file == DOORS);
        let listed = NO_WAY_SHOWN.iter().any(|(card, why)| *card == id && why.trim().len() >= 20);
        if spec.lacks_question_tool {
            // Cursio gives the agent its own tool, because its card says that it has none (or none in every mode): the cell names a test of that tool.
            assert!(by_cursios_tool, "{who}: its card lacks a question tool, so Cursio's own is the way it asks, and its cell names no test of that tool");
            assert!(!listed, "{who}: it is given Cursio's own tool and is not on the list of those with no way shown");
        } else {
            assert!(!tests.iter().any(|(file, _)| *file == TOOL_ASK), "{who}: its card has a way of its own, and its cell names a test of Cursio's tool");
            assert_eq!(tests.is_empty(), listed, "{who}: a card that is given no tool of Cursio's is on the list of NO_WAY_SHOWN exactly when no test shows a way of its own");
        }
        // The second mode of the agent's own protocol that carries the questions of its tools (`rpc_ui`) is a way that the Thread has to ask: a test of it is named.
        if spec.rpc_ui.is_some() {
            assert!(tests.iter().any(|(file, _)| *file == OMP_UI), "{who}: its card has a mode of its own for the questions of its tools, and its cell names no test of that mode");
        }
        // A card that names the field of the person's own words in its form has that line tested.
        if spec.elicit_other_suffix.is_some() {
            assert!(matches!(cell(id, Ask::Text), Cell::Tested(..)), "{who}: its card names the field of the person's own words in its form, and no test shows it");
        }
    }
    let listed: Vec<VendorId> = NO_WAY_SHOWN.iter().map(|(card, _)| *card).collect();
    assert!(listed.iter().all(|card| VendorId::ALL.contains(card)), "the list of cards with no way shown names a card that is not one: {listed:?}");
    // Mended to the new fact (b4733): OpenCode is given Cursio's tool and is off the list (it was the first line), so the card that is checked for being on it once is Gemini CLI.
    // Mended to the new fact (2026-12-06): Gemini CLI is given Cursio's tool and is off the list as well (it was the first line then), so the card that is checked for being on it once is Grok.
    assert_eq!(listed.iter().filter(|card| **card == VendorId::Grok).count(), 1, "Grok is on the list once");
    assert!(!listed.contains(&VendorId::OpenCode), "OpenCode is given Cursio's own tool and is not on the list of those with no way shown");
    assert!(!listed.contains(&VendorId::Gemini), "Gemini CLI is given Cursio's own tool and is not on the list of those with no way shown");
    assert!(!listed.contains(&VendorId::Hermes), "Hermes Agent is given Cursio's own tool and is not on the list of those with no way shown");
}

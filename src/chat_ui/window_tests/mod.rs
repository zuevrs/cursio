//! The chat window over a real pane and a real session, in GPUI's test context: what the field, the files and the picks do when what
//! was said could not be sent, and when a message is taken back into the field. No agent runs: the program of the pane is told by hand.

use super::slots::Slot;
use super::*;
use crate::chat::Event;
use crate::session::Session;
use crate::wire::PaneInfo;
use crate::testkit::wire::pane_info_for_test;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowOptions};

/// A file that goes along with a message, in a folder of this run's own.
fn a_file(name: &str) -> PathBuf {
    let dir = crate::testkit::scratch::dir("chat-window");
    let path = dir.join(name);
    std::fs::write(&path, name).unwrap();
    path
}

pub(super) use crate::probe::WindowGuard;
use crate::probe::lock_window;

/// A chat window over the pane of an agent that is ready and has said `said` (the conversation is told from its beginning). The
/// session is one of this process; when `up` is false it is let go of at once, so that it is down as a far computer's is when its link
/// drops, and what is said to it goes nowhere.
pub(super) fn chat_window(
    cx: &mut TestAppContext,
    up: bool,
    said: Vec<Event>,
) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let guard = lock_window();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let ctx_dir = crate::chat::context_dir();
        let _ = std::fs::create_dir_all(&ctx_dir);
        let _ = std::fs::set_permissions(&ctx_dir, std::fs::Permissions::from_mode(0o700));
    }
    let session = Session::connect(false).expect("a server inside the test");
    if !up {
        session.close();
    }
    let info = PaneInfo { process: "cursio".into(), ..pane_info_for_test(3) };
    let theme = Theme::new(Appearance::Dark);
    cx.update(|cx| {
        gpui_kit::init(cx);
        let terminal = cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx));
        // The stand-in session has no pane 3 on its server: unregistering the sink before the server's
        // "no such pane" reply arrives keeps the "session reads" OS thread from waking GPUI's test scheduler.
        session.unregister(info.id);
        let mut events = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
        events.extend(said);
        terminal.update(cx, |terminal, cx| terminal.hears(&events, cx));
        let (handle, view) = gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut view = ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx);
                view.draft_task = None;
                if !view.draft(cx).is_empty() {
                    view.composer.update(cx, |input, cx| input.set_value("", window, cx));
                }
                view.mentions = Default::default();
                view
            })
        })
        .expect("a window");
        (guard, handle, terminal, view)
    })
}

/// `chat_window` with the work of a turn set as a person's Thread has it (`Calls::Grouped`): a run of two or more rows of work is one closed line.
/// `chat_window` itself is a Thread as a test's config has it (`ThreadCalls::unsaid`: a row for each call), so that what the older tests pin is still pinned.
pub(super) fn grouped_window(cx: &mut TestAppContext, up: bool, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    with_test_calls(Calls::Grouped, || chat_window(cx, up, said))
}

/// The notes of the window's own that the conversation holds.
fn notes(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    let log = terminal.read(cx).chat().expect("a conversation");
    log.items
        .iter()
        .filter_map(|item| match item {
            Item::Note { text, bad: true } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

// ---- R43: the commands of the window's own after a `/` ----

thread_local! {
    /// What `ChatView::tell` was asked to say to the agent, in order: no agent runs here, and nothing else shows what the window said.
    static TOLD: std::cell::RefCell<Vec<chat::Input>> = const { std::cell::RefCell::new(Vec::new()) };
}

thread_local! {
    /// What `ChatView::tell` was asked to say, with the id of the conversation of the Thread that said it, in order: where a test is about WHICH
    /// of several Threads was told, and in what order (`workspace/continue_all_window_tests.rs`).
    static TOLD_BY: std::cell::RefCell<Vec<(Option<String>, chat::Input)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Called by `ChatView::tell` itself, before it sends, with the conversation of the Thread that tells.
pub(super) fn told_by(session: Option<String>, input: &chat::Input) {
    TOLD_BY.with(|told| told.borrow_mut().push((session, input.clone())));
}

/// Called by `ChatView::tell` itself, before it sends.
pub(super) fn told(input: &chat::Input) {
    TOLD.with(|told| told.borrow_mut().push(input.clone()));
    link_rule::before(input);
}

/// What was said to the agents since `forget_told`, and by which conversation.
pub(super) fn said_by_threads() -> Vec<(Option<String>, chat::Input)> {
    TOLD_BY.with(|told| told.borrow().clone())
}

/// What was said to the agent since `forget_told`.
pub(super) fn said_so() -> Vec<chat::Input> {
    TOLD.with(|told| told.borrow().clone())
}

pub(super) fn forget_told() {
    TOLD.with(|told| told.borrow_mut().clear());
    TOLD_BY.with(|told| told.borrow_mut().clear());
}

/// An action as the window hears it, whichever the keymap or the palette said it, in an update of its own. `Window::dispatch_action` only asks for the action: it runs AFTER the
/// update that asked for it, so what it did is read in the next update and never in the same one (a test that dispatched and read in one update read the window as it was before:
/// two tests of the keys that format the field were red for it, `format_keys.rs`). What the action began is run before this returns, as `TestAppContext::dispatch_action` does,
/// which takes the action by its type and not boxed.
pub(super) fn dispatch_action(cx: &mut TestAppContext, handle: AnyWindowHandle, action: Box<dyn gpui_kit::Action>) {
    cx.update_window(handle, |_, window, cx| window.dispatch_action(action, cx)).expect("the window is open");
    cx.run_until_parked();
}

/// `dispatch_action`, and then what `read` makes of the window in the next update: what it gives is what the action did.
pub(super) fn dispatch_then_read<R>(cx: &mut TestAppContext, handle: AnyWindowHandle, action: Box<dyn gpui_kit::Action>, read: impl FnOnce(&mut Window, &mut App) -> R) -> R {
    dispatch_action(cx, handle, action);
    cx.update_window(handle, |_, window, cx| read(window, cx)).expect("the window is open")
}

mod composer_and_bar;
// The line that a plugin puts under the field of a Thread (`composer.line`, b2607).
mod plugin_line;
// The lines that plugins add to the menus of a message, of selected words and of the field, and what they make (`plugin_acts.rs`).
mod plugin_acts;
// The same when the answer is late: what goes along with the draft (quotes, files, pastes) through the yes, Cancel, a retry and Undo (`plugin_acts_late.rs`).
mod plugin_acts_late;
// A plugin that is turned off, taken away or changed while its line is out: the asking and the card are put away and the draft stays (`plugin_acts_withdrawn.rs`).
mod plugin_acts_withdrawn;
mod permit_card;
mod always_says_what_it_covers;
// The kinds of call that a Thread allowed for its session, as the page of its agent lists them and forgets one.
mod allowed_list;
mod ask_key_hints;
mod todo_marks;
mod plan_window;
mod ask_lost_answer;
mod ask_record;
mod queue_drag;
mod plan_leaves;
mod plan_answer;
mod pinned_bar;
mod timeline_and_rows;
mod mentions_and_drafts;
// An `@` in a Thread whose agent has more than one folder (`more_files`).
mod more_folders_at;
mod draft_carry;
// A Thread that is started again from an earlier message keeps the messages that waited in its queue: what the restart tells, and how they come back in the field.
mod restart_waiting;
// The same, where the messages that waited had placed pictures in their words: each comes back as a chip in its place and the labels count on from the first to the last.
mod restart_pictures;
// The same, where the files of the messages that waited are more than a message carries: the field takes what a message carries and the rest are put aside in the order they were sent, none let go of.
mod restart_files;
// The slot of the draft with more files than a message carries (the case above, seventeen files in three messages): the files past the most stay in it and come with the next messages, each once.
mod stash_overflow;
// The draft that was put aside goes on with the Thread that takes the place of one that is put back in its pane (a restart, a switch of agent), as a copy, once, and the files past the most with it.
mod stash_carry;
// The field of a Thread whose first message waits for a worktree: what was written in it after the press goes on with the Thread, and the words that were pressed do not.
mod first_message_field;
// The files of that first message: the ones that were pressed go with it, and one that was dropped on the field after the press is the person's still.
mod first_message_files;
// Escape twice on the empty field of a Thread of an agent that is not omp: the edit of the last message.
mod escape_edit;
// The draft that Control-S puts aside in the field of a Thread: the key, the field and the next message.
mod draft_stash;
// What a draft that is aside carries in the Thread of every agent (its caret, its files, its pictures), and what a message written meanwhile does when it fails, when a queued message is changed, at a restart.
mod draft_aside;
// Control-G in the field of a Thread: the words go to the window for the person's editor, and what it leaves comes back.
mod draft_editor;
mod edit_and_revert;
mod menus_and_slash;
mod bang_line;
mod bars;
mod light_rows;
mod fold_failures;
mod loaded_runs;
mod keyboard;
mod new_room;
mod new_room_starters;
mod narrow_rules;
mod narrow;
// A card of two questions that took words while its pane was too small for it answers when the pane is big again.
mod ask_card_small_pane;
mod new_room_glide;
mod field_glide;
mod field_boxes;
mod composer_axis;
// The menu of the `+` and the mic in the send's place, as the owner's A959 draws them like Cursor's.
mod changed_ways;
mod code_buttons;
mod mic_in_place;
// What a spoken conversation hands to a Thread and what it leaves alone: the field, its files, the held words, a question that waits.
mod voice_call;
// What one reply that was written for several Threads asks of one Thread: its words alone, the book and card of every message, and the reasons it is refused (`reply_say.rs`).
mod reply_door;
// Where words that were said while the agent works may go beside its turn, and that only a press sends them there.
mod voice_follow_up;
// The wave beside the microphone: the way in to a conversation, in the bar and, where the room is short, in the overflow's list.
mod voice_strip;
// The field of the message that words, a paste and typing make together in a conversation, and the Thread's own field that it leaves as it was.
mod call_message;
mod voice_wave;
// The way that the wave begins a conversation in: the one that the person chose last, hands-free until they chose to hold.
mod voice_wave_way;
// The list behind the overflow in a window that is short of room: its rows stand inside the window, and the keys, a press at the end of a row, Escape and a press away all reach it and leave it whole.
mod overflow_reach;
mod screen_share;
// What a press on a window of the screen button's list tells the controller of the desktop, so that the yes that follows is to that window.
mod screen_chosen;
mod screen_picture;
mod screen_preview;
mod screen_station;
mod screen_strip;
mod screen_strip_displays;
mod screen_keys;
mod screen_typed;
// The Voice screen: where a conversation is tied to the Thread and its share goes on, the picture the agent saw, the ring and the step it took stand in place of the list, and its controls are the person's presses.
mod voice_screen;
// What the Thread says of words that were SPOKEN and heard by its screen control, as it says it of typed ones.
mod screen_heard;
// What the list of the screen button says where macOS has not let this copy of Cursio record the screen or the system gives no list of windows, and what it still offers.
mod screen_list_notes;
// What stands behind a no of macOS to the copy that asks (a switch that is on and a copy that does not know it, a trial, a build signed for itself, a look that was not made), and the list that does not wait for it.
mod screen_list_standing;
// The way back from a recording that macOS has not let Cursio have, at the `+` and at the list of the screen button: a no, a switch turned on while Cursio runs, a window that closed and a pick made again, each with Accessibility on and off.
mod recording_recovery;
// A conversation's words are handed to the session that is in front at the moment they are, and not to one that the account in use would replace.
mod session_actions_voice;
mod plus_menu;
mod tip_keys;
mod way_to_the_end;
mod composer_menu_still;
mod field_edges;
mod silent_start;
mod undo_all_remote;
// Going back to a message in a Thread whose files are on another computer: the conversation goes back and the person is told that no file was.
mod revert_on_a_computer;
// `Fork from here` and `Go back to here` follow what the session of the Thread can do from a message (`chat_branch`): offered, explained and refused by it.
mod branch_ways;
mod undo_scopes;
mod undo_turns;
// An undo of a turn tells the agent which files are back as they were, once, and only the ones that were put back (`undo_tells_agent.rs`).
mod undo_tells_agent;
mod edits_card_undo;
mod made_file_left;
mod undo_outside_left;
mod undo_patches_outside;
mod edits_head_narrow;
mod suggested_files;
mod perf_thread;
mod no_corner_creature;
mod glyph_field;
mod glyph_field_clicks;
mod glyph_field_ground;
mod dead_ends;
mod undrawn;
mod continue_where;
mod ask_hide;
mod history_rail;
mod history_window;
mod send_top;
mod send_recovery;
mod unsent;
mod unsent_restart;
// What a Thread keeps of the words that were said into a call, once the call and the book of messages have let go of them.
mod spoken_rows;
mod later_send;
mod session_agents;
mod prompt_cache;
mod prompt_card;
mod prompt_end;
mod prompt_keyboard;
mod prompt_walk;
mod prompt_ways;
mod sticky_moves_no_row;
mod sticky_rows;
mod strip_reach;
mod picture_alone;
mod folder_removed;
mod strip_narrow;
mod strip_left;
// The column of a Thread stands at one left edge from the first message on, so that the second moves nothing (his A1083a).
mod column_from_first_message;
mod strip_lists;
mod thread_calm;
mod thread_look;
mod strip_press;
mod carried_narrow;
mod not_open;
mod footer_card_theme;
mod reading_place;
mod reading_place_told_again;
// Where a Thread was read is gone back to by the next window from the file that the first one left (a restart), by message, by call and by turn, and never over a reader's own move.
mod reading_restart;
mod omp_settings;
mod omp_settings_ends;
mod thoughts_off;
mod ask_one;
mod ask_form_pages;
mod ask_form_record;
mod tool_rows;
mod tool_pictures;
mod omp_sheet_kit;
mod agent_settings_doors;
mod slash_manage_skills;
mod omp_sheet_start;
mod omp_sheet_roles;
mod omp_sheet_tab;
mod copy_overlay;
mod cursor_pairs;
mod fast_mode_home;
mod model_foot_row;
mod context_doors;
mod ghost_chips;
mod model_menu;
mod effort_card;
mod effort_card_frames;
mod effort_card_widths;
mod effort_gap;
mod effort_creature;
mod row_look;
mod family_cost;
mod family_card;
mod ask_card_calm;
mod ask_card_keeps;
mod plan_strip_calm;
mod new_room_sheet;
mod sheet_click_away;
mod dsh_screen;
mod ask_card_short;
mod bare_table_rows;
mod element_chip;
mod annotation_chip;
mod chip_kind_once;
mod media_row;
mod attach_row;
// A picture that is pasted, dropped or picked stands in the words at the caret and is told with a label (`pictures_in_words.rs`).
mod pictures_in_words;
mod peek;
mod paste_chip;
mod paste_chip_undo;
mod paste_hidden;
mod paste_screenshot_folder;
mod retry_line;
mod selection_bar_keys;
mod read_aloud;
#[cfg(windows)]
mod ctrl_c_stops_on_windows;
mod selection_bar_esc_field;
mod selection_bar_look;
mod form_calm_rest;
// The mode that the agent begins in is no chip of the bar (build224, A3).
mod start_mode_calm;
mod form_calm_strips;
use composer_and_bar::*;
use mentions_and_drafts::*;
use edit_and_revert::*;
use menus_and_slash::*;
pub(super) use foot_height::{drawn_with_card, frames_with_card};
mod file_chip_x;
mod omp_field_stays;
mod sticky_ground_glass;
mod stale_file_names;
mod start_line_anew;
mod held_messages;
mod start_line;
mod switch_first_frame;
mod ways_up;
mod family_offers;
mod family_question_set;
mod letter_on_words;
mod live_line;
mod first_words_window;
mod russian_names;
mod field_words_window;
mod addressee_window;
mod assistant_draft_scope;
mod assistant_space_window;
mod restore_in_update;
mod circle_places;
mod follow_and_line;
mod line_clear_of_row;
mod find_strip;
mod effort_menu_block;
mod effort_menu_keys;
mod effort_menu_looks;
mod effort_menu_reset;
mod model_menu_narrow_lists;
mod model_menu_under_300;
mod models_odd_accounts;
mod models_odd_levels;
mod models_odd_menu;
mod models_odd_narrow;
mod models_odd_picks;
mod models_odd_unnamed;
mod field_while_looked_up;
mod recall_earlier;
mod recall_files;
mod queue_files;
mod recall_late_history;
mod ask_command_whole;
mod omp_screen_names;
mod omp_resume_sheet;
mod omp_model_sheet;
mod omp_settings_by_command;
mod fields_follow_the_look;
mod omp_history_sheet;
mod history_project_sheet;
mod omp_info_sheets;
mod omp_tree_sheet;
mod menus_follow_the_look;
mod thread_authors;
mod thread_authors_three;
mod hit_light;
mod ask_attach;
mod at_thread;
mod at_passages;
mod at_assistants;
mod at_assistants_pair;
mod at_citations;
mod cite_plan;
mod cited_pictures_field;
mod quote_source;
mod side;
mod banner_answer;
mod banner_continue;
mod rail_answer;
mod board_answer;
mod rail_ticks;
mod retrying_line;
mod carry_account;
mod carry_too_long;
mod request_id_doors;
mod table_cells_copy;
mod switch_account_computer;
mod side_fit;
mod interactions_over;
mod preview_swap;
/// The time of day under a message that was told again from the session's own history: the file's, or none (b570).
mod replay_times;
/// The buttons and the time under the last answer of a Thread that was told its session again, in the way of each agent's replay (build225 item 1).
mod replay_strip;
/// The Thread that comes back from the agent's own screen stands still while its session takes the place of the preview (build225 item 4).
mod replay_no_jump;
mod ask_attach_set;
// A card that a new ask of its number replaces starts from nothing (b4023).
mod ask_card_replaced;
// Where a keyboard that a sheet over the window took goes back to in a Thread that asks.
mod ask_keeps_place;

// The rows of the Thread list at the sizes of a real person (`night_scaling_not_quadratic`): they need what a window test has, so the file is kept with the
// other rows in `src/scale_audit_tests/` and reached from here.
#[path = "../../scale_audit_tests/thread_view.rs"]
mod scale_thread_view;
mod real_dsh_bar;
mod real_switches;
mod quiet_caret;
mod inline_code_double_click;
mod follow_idle;
mod answer_copy;
mod pasted_pictures_kept;
mod user_link_box;
mod mermaid_rows;
mod answer_angles;
mod anchor_above;
mod draft_marked_text;
mod duplicate_results;
mod git_slash;
mod issue_chips;
mod stop_note_narrow;
mod sender_head;
mod long_line_rows;
mod commit_halfway;
mod bar_stands;
mod mermaid_copy;
mod message_time;
mod time_once;
mod user_unframed;
mod user_unframed_height;
mod dated_stamp_room;
mod small_hands;
mod picture_viewer_sheet;
mod family_how;
mod day_line;
mod kept_breaks;
mod subagent_card;
mod helper_card_facts;
mod new_room_menu;
mod scroll_scan;
mod scroll_proof;
mod scroll_walks;
mod scroll_way_back;
mod scroll_buttons;
mod latest_pill_press;
mod pill_while_scrolling;
mod scroll_changes;
mod omp_plan_held;
mod typed_whole_command;
mod switch_way_held;
mod plan_of_its_turn;
mod roster_after_turn;
mod foot_agent_row;
mod agent_list_way_in;
mod sticky_card_lines;
mod msg_menu_keyboard;
mod family_question_lines;
mod line_clamp_kit;
mod sticky_card_corners;
// What stands over the list while a message that was sent rests at the top of it: none of the card before it, and the card coming and going as the reader goes (`sticky_after_send.rs`).
mod sticky_after_send;
mod instruction_note;
mod refused_open_note;
mod thought_line;
mod calls_grouped;
mod govern_folder;
mod govern_path;
mod foot_undo;
mod foot_row_chips;
mod tools_chip_list;
mod tools_one_row;
mod tray;
mod secret_card;
mod sign_in_card;
mod sign_in_refused;
mod quiet_start;
mod rows_whole;
mod follow_calm;
mod foot_height;
mod foot_ask_opens;
mod new_room_strip_comes;
mod foot_card_empties;
mod foot_band;
mod foot_one_place;
mod files_strip_docked;
mod files_chip_ink;
mod needs_the_person;
mod pointer_again;
// The first message after a quiet return goes with the brief of what the agent has not seen, whichever comes first: the agent up, or the window's decision of the brief.
mod return_first_words;
// The first message in an assistant's Thread goes with who the assistant is, once, with the first words that are no command; a Thread that is no assistant's is told nothing.
mod standing_first_words;
mod live_line_stop;
mod ask_command_once;
mod plan_card;
mod live_waits;
mod shown_paths;
mod command_tail;
mod text_only_draft;
mod question_row;
mod empty_turn;
mod live_waits_async;
mod omp_sheet_foot;
mod send_flip;
// A message that begins with an indent goes to the agent with it, by every way a message goes (`view_draft::with_indent`).
mod indent_kept;
// The end of a Thread at work goes up over a move for everything that comes in, in no step.
mod end_of_reply_steps;
// A long answer that comes in a wall, read frame by frame at the end of the Thread (the glide's time, the end of the turn, the cut into rows).
mod wall_pace_steps;
// The first line of a small menu that a key opened.
mod small_menu_first_line;
mod model_stars;
mod model_notes;
mod paste_picture_file;
mod start_table;
mod hunk_head_narrow;
mod model_list_edge;
mod find_all_fold;
// The row of the lines that the card of a long command leaves out has a way to read them, and what is read comes in in its order (`filed_middle_window.rs`).
mod filed_middle_window;
mod table_cells;
// A table of an answer takes the two edges of the box that the person wrote in, as a block of code does (b4543).
mod table_edges;
mod numbered_block;
mod list_lane;
mod chip_lists_narrow;
mod forced_level_menu;
mod ran_level_menu;
mod report_row;
mod family_head_buttons;
mod family_waiting;
mod file_drop_after_key;
mod file_drop_quiet;
mod files_row;
mod printed_call;
mod web_search;
mod plan_outcome;
mod code_scroll;
mod rule_block;
mod remote_picture;
mod table_copy;
mod stale_content_names;
mod blank_words;
mod thread_edges;
mod thread_gaps;
mod wake_note_row;
mod thread_foot;
mod scroll_feel;
mod wheel_glide;
mod wheel_screens;
mod wheel_native;
mod page_keys;
mod jump_glide;
mod jump_inset;
mod call_end_row;
mod call_fold;
mod thread_rubber_band;
mod reflow_ease;
// The scenes a Thread lives through, drawn frame by frame, and what the detector of a flash says of each (`flash_frames`).
mod no_flash_scenes;
mod live_run_geometry;
mod details_fold;
mod read_pictures;
mod command_ink;
mod review_action;
mod review_card;
mod review_once;
mod review_run;
mod review_scenes;
// A review that reads is seen to be at work: the mark and the seconds on its card, what it does under its name, and both gone in the frame that has the answer.
mod review_alive;
// The foot of the card of a review that reads has ONE button, `Stop`; after the answer it has `Dismiss`, `Open` and `Send to`.
mod review_stop;
// A review that is asked is seen to begin: the head of its card in sight when the Thread follows its end, and the eye of the strip under its turn with the mark.
mod review_in_sight;
mod start_page_tiles;
mod isolation_chip;
mod isolation_first;
mod held_not_read_back;
mod revived_key;
// The words of a Thread of a Computer are kept for that Computer, from the first read: pane 7 there is not pane 7 here.
mod computer_words;
// A Stop that did not go while the link of a Computer was being mended is not said when it is back.
mod computer_link;
// A question that waits while the link of a Computer breaks and is mended: the way to its card, the card as it was, what was written beside it, and what is not said twice.
mod reconnect_question;
// A Stop belongs to the turn it stopped: the next turn, begun in the same burst or told again after the link was mended, is not shown as stopped.
mod stop_in_the_next_turn;
mod left_card;
// The plan is said in one place: where the tab list says it at its foot, the line under the field is not drawn (`limits_strip`).
mod list_limits_line;
mod isolation_note;
mod isolation_making;
mod isolation_halt;
mod stop_not_heard;
mod ask_long_list;
// A row with a line of words under its label keeps the height of both where its list scrolls (`night_ask_cards_all_agents`).
mod ask_rows_notes;
mod math_typeset;
mod plan_door;
mod restart_cut;
mod turn_hold;
mod work_block;
// A press on the row of a command that has gone on for long, with a question waiting: the last lines it printed, the command that ends on the way, Back to the draft and the keyboard, and the call after a reconnect.
mod long_command_jump;
mod returned;
mod composer_row_window;
// omp's approval mode as the access chip of a Thread of omp, in the window (`omp_approval`).
mod omp_approval_chip;
mod omp_context_door;
// What the tray of the ring draws of what the context is made of, the report that opens over the Thread from it, and the way back.
mod context_report;
// The tray of the ring of omp, whose context is totals until it is asked: its one action, its answer, and what is not drawn.
mod omp_totals;
// What the context extension of Cursio says, drawn in the tray of the ring and the report.
mod omp_extension_views;
mod slash_reply_ink;
mod model_agent_tabs;
mod agent_strip_fits_card;
mod agent_strip_return;
mod model_tab_names;
mod model_pick_keeps_draft;
mod model_tabs_read;
mod model_tabs_retry;
mod model_tabs_foot;
mod composer_one_row;
mod slow_frames_told;
mod scroll_cost;
mod slow_shell_start;
mod doors_narrow;
mod omp_login_sheet;
mod omp_logout_sheet;
mod silent_busy;
mod family_starting;
mod hostile_third;
// What one very long message holds in the field and in the Thread, step by step: a measure to read, run alone.
mod long_message_memory;
// A field of as many words as a frame would cost much to lay out is a chip over a file, as a long paste is.
mod big_field;
// Where a selection over several rows is lost: a measure to read, run alone.
mod selection_over_rows;
mod run_block;
mod at_git;
mod at_agents;
mod command_looks;
mod earlier_by_itself;
mod binary_and_slash;
// The well of an open row of work stands at the two edges of the row's header (b4544).
mod well_edges;
mod dsh_rows_window;
mod model_efforts;
mod new_room_low;
mod page_pickers;
mod thought_words_under_labels;
mod at_menu_eight;
mod at_index_roots;
mod offers_inside_pane;
mod live_line_stream;
mod git_chip_ground;
mod list_soft_edges;
mod list_arrival;
mod strip_cluster;
mod strip_fade;
mod pointed_corner;
mod well_rule;
mod turn_end_lines;
mod failed_command_press;
mod closed_line_words;
mod continue_beside_retry;
mod quiet_stopped_line;
mod failed_turn_card;
mod tabular_figures;
mod count_rolls;
// The seconds that a Thread at work counts (the time of the live line, the count of a start, the count of a Stop) change where they stand, a second at a time, and never roll.
mod seconds_in_place;
mod verb_entry;
mod say_it_once;
mod command_row_plain;
mod live_line_purpose;
mod live_line_todos;
mod thread_cards_one_style;
mod air_rows;
mod note_rule;
mod ring_size;
mod pill_goes;
mod effort_menu_steady;
mod live_line_stopping;
// `Stop and send again` in a window: the press stops the turn once and says the same message once more.
mod stall_retry;
mod native_subagent_card;
mod helper_card_model;
mod helper_intro;
mod git_ci_row;
// The undo of a turn that another agent worked in the folder of: it asks, names the files that are not this agent's, and puts back only its own on the answer.
mod company_undo;
// The row of a compaction (b2066): a hairline with its numbers when it was done, one warm line with `Try again` when it failed.
mod compaction_row;
// The line that says the agent changed the model or the effort by itself (b2076): warm for a model, quiet for an effort, none for what the person set.
mod model_line;
// The card that says what a switch of agent ends (b2080): the Thread's side, and what its two buttons tell the window.
mod leaving_card;
// `Resume at 18:40` on the limit line (b2064): the Thread's side, with the window's answer given by a stand-in.
mod resume_at_line;
// What the agent told of its plan is the account in use's: a Thread that runs on another has no chip, no line and no reset of it (`limits::shown_on`).
mod thread_account_plan;
// The card of the plan that a Thread opens is of the account it runs on, also while the account in use moves with the card open (`limits_card::Fallback::account`).
mod thread_account_card;
// The last row of a Thread has air over the strip docked on the field, the line of finished tasks too (his A984f).
mod last_row_air;
// A card that ends the Thread is not behind that strip (b2254, b2222, b2317).
mod end_card_over_strip;
// A Manager whose helpers are at work names them in its live line (his A949a, gap 4): the roster that the window tells the Thread, asked for the panes that work.
mod live_line_helper;
mod cache_hint_window;
// The model's one list (an agent with nothing under the second hairline) keeps the field of the empty Thread where it stands, as the first menu does (his A984a, fix464).
mod model_list_field_stays;
// The first menu's tab of an agent that has no list says why and has no field, and the keys stay the menu's (his A986f, fix468).
mod model_tab_no_list;
// A line of the strip let go on another moves where the first words of the Thread stand as a row of the conversation (b2280).
mod held_strip_drop;
// The words of the rows of work begin at the edge of the prose and the chevron of a line that opens is drawn only under the pointer or while it is open (his A987a, b2486 and b2487).
mod words_at_the_edge;
// The line of a batch of work in Cursor's words, and its present verb while the batch is open (his A987a, b2488 and b2489).
mod batch_line;
// The room of the line of a turn at work stands (b2503), and a call that is only half told is not drawn while the link is down (b2504).
mod half_told_call;
// The words that say that the link is picked up again are no flash: they come at 400 ms and stay 400 ms after the link is back.
mod link_word;
// The time that his message was sent: in the row of its copy button, and no room taken.
mod sent_time_corner;
mod live_line_room;
// `/ask` of Cursor Agent and `/agents` of OpenCode are the window's words for a mode of the agent's own (b2396, b2397).
mod slash_mode_words;
// `/copy`, `/skills` and `/help` are the window's own in a Thread of any agent, where an agent's screen has them (b2398, b2400, b2401): the last answer on the clipboard,
// the sheet of the skills, a card of the commands of the Thread.
mod slash_copy;
mod slash_skills;
// `/mcp`, `/mcps` and `/connectors` open the sheet of the agent's servers, for Cursor Agent, OpenCode and pi.
mod slash_servers;
mod slash_help;
// `/exit` and `/quit` close the pane of the Thread (b2399).
mod slash_exit;
// `/upgrade` asks the window to run the update of the Thread's agent, by the key of its card.
mod upgrade_door;
// The tip of the Thread's path names the folders that the Thread was started with besides its own.
mod given_folders_tip;
// What is typed into the Thread's field is in the draft and drawn, after each state that a Thread goes through (his A998e, fix477).
mod typing_after_each_state;
// The door of /settings in a Thread with no sheet of its agent names the way to the agent's screen as the window names it now, as the typed word does.
mod settings_way_held;
// A Thread that nobody has written to says nothing of a change of a setting, a typed command answers, and a line never says a level that the agent does not hold (his A998c, fix474).
mod first_screen_notes;
// The card of the helpers is the open state of the tab `Agents N`: one box with the strip and the field, and the tab counts every helper that was started (his A992, H1 way A).
mod family_one_box;
// The head of that card has no sign of a git branch before its words: a helper is no branch (his A992, H2 way A).
mod family_head_sign;
// The row of a helper in the card has one look: a dot and its word in the ink of the state, Open and Stop as two quiet pictures, `Stop all` quiet (his A992b).
mod family_row_look;
// The first menu of the model on the chip of an agent with one list or with nothing to choose, where more than one agent is ready (his A994, b2224, b2257 and b2320).
mod one_list_tabs;
// The live line says nothing where its call is a row in sight, and no `Writing` where the agent's text streams (his A987a, b2490 and b2493).
mod live_line_rows;
// The pitch under the batch line, 36 points, and the same room from the first frame of the line to the last (his A987a, b2492).
mod live_line_pitch;
// (`live_line_mark` and `creature_loop` stood here: the creature that stood before the live line's words is gone, and what they pinned was its box, its place and its loop as the line drew them.)
// The quiet of a start is six seconds, longer than the starts that a person's own window has (his A998d, fix478): nothing of it is told in the first six, the line comes with its count.
mod start_quiet_six;
// The card of a long command that is at work follows the line that is being written, and a command that is over is cut at its head.
mod command_follow;
// The search of the first menu of the model has the button that empties it, in the menu of the Thread's own list and under the row of tabs.
mod model_search_clear;
// The strip over the field says nothing of the Mac's load, whatever the Mac is doing (his A1085f).
mod no_busy_chip;
mod time_keeping;
// A Thread in a tab behind the one in front keeps no beat and is not drawn by the seconds; it counts again from its log when it comes to the front.
mod behind_tab;
// The button that the card of a session that is gone has besides Try again reaches the window as what it means: a new Thread (b2231).
// The two buttons that the card of a start that went wrong has besides Try again reach the window as what they mean: a new Thread, and the Agents page (b2231, b2232).
mod dead_end_ways;
// The right button on a Thread where no row, card or field takes it asks the window for the menu of the pane, once, and a message, a block of code, a link and the field keep theirs (his A998f, fix476).
mod thread_pane_menu;
// A line of the strip let go on another moves where the first words of the Thread stand as a row of the conversation (b2280).
// An old Claude Thread has its field free and no card over it: the dim clause while it loads, the message that goes, the one quiet line of the cache where a turn lived here.
mod cold_thread_field_free;
// What a view holds of the settings that the window gives every open Thread, for the test of the side card's view (b2958).
mod settings_held;
// The chip of a window that a key took the picture of: one chip, called by its app and its title, with the file under it (b2604).
mod window_chip;
// The chip of words that were selected in a Terminal: one for each quote, in the order they were put in among the files, taken off and put back one at a time, and never given another's words.
mod excerpt_chip;
// The `+` of the field offers the windows of other apps where the capture is on (b2604).
#[cfg(not(all(windows, not(test))))]
mod attach_window;
mod card_reply;
// How long a finished turn took is the title of the stamp under its answer (b2499).
mod turn_time_title;
// A message typed in a Thread whose agent ended resumes the Thread and goes with it; the band keeps its button for the press without one (b2415).
mod resume_by_message;
// `Move to background` on the row of a command that is at work, where the agent's steer moves it (b1699).
mod command_background;
// A link of a Thread goes where the setting `Web links` says: the system's browser, or Cursio's own Browser through the window (b2674).
mod web_links_setting;
// The three switches of the Thread's find bar at every width of the pane, the keys that turn them, the field's empty button and the words of a pattern that does not parse (b2692, b2675).
mod find_switches;
// The row of Antigravity in the Thread's list of agents is made from the facts of its card: its tip says its command and what the card lacks (`antigravity_row.rs`).
mod antigravity_row;
// A star pressed in the first menu's tabbed list moves no row while the menu is open, and the next opening has the starred model first (the stars of `model_stars` where the menu has tabs).
mod model_tabs_stars_stay;
// A message that waits for room under the limit on how many Threads work at once: a row of the Queue, with a note that says what it waits for.
mod queue_room;
// The same where the program of the pane ends: the note is gone.
mod interactions_room_over;
// What is being typed survives what the program of the pane tells the window now and told it not before.
mod interactions_new_events;
// A message taken back to be changed, when the program of the pane ends while it is in the field.
mod interactions_edit_over;

// The agent's own helpers as ONE shut line under the programs that a command left, which opens into rows with no Stop (b2648).
mod tray_own;
// A program of the Thread that is one of the servers omp said it mounted is the agent's own and not what a command left, whichever the window hears first (b2652).
mod tray_servers;
// Which key sends from the field of a Thread and what the key that sends does while the agent works, read from the keys themselves (`send_with`, `send_while_working`).
mod send_keys;
// How wide the column of a Thread is and whether the long lines of code and of a diff wrap, as an open Thread takes them up (`thread_width`, `wrap_code`).
mod column_look;
// The choice `Hide calls` in a Thread that is open: the rows of the calls that worked, of all of them and of the thoughts go and come back, and the live line says what the agent does where its call has no row (`hide_calls`).
mod calls_hidden;
// The find of a Thread that is made under `Hide calls`, or with the thoughts left out, looks where the rows are: the calls and the thoughts that have no row are not counted, as in a Thread that is told the choice after it is made (`find_update`).
mod find_follows_rows;
// The find of a Thread of some hundreds of rows is read in turns between the frames, and says what a find in one go says, whatever the agent said or changed in between; the words, the files and the place that is read stay (`find_go_on`).
mod find_long_thread;
// The find of a Thread that is read while the agent's words arrive in pieces: what it counts is what a plain search of the rows counts, whether the words are typed, taken back, told again or the bar is shut in between (`find_update`).
mod find_arrivals;
// The draft that Control-S puts aside and the find of the Thread each keep to their own: the walk over a long Thread, the slot, the field with its selection and its files, and a restart (`find_and_draft_aside`).
mod find_and_draft_aside;
// A Thread's rows lie in a file while it is out of sight and unread, and come back whole where it is read: the same look, a scroll up to a filed row, the find of a word that only a filed row has (`chat::Rows`).
mod rows_filed;
// What the window made for the rows that are above the ones it builds (the blocks of their answers, their stops) is let go of when the built rows move on, and made again where those rows are asked for.
mod rows_let_go;
// The card of a request for secrets says where what is typed goes, and that the agent is not shown it (b2752).
mod secret_to_card;
// A block whose language is `visual`: code until the switch is on, then a card with its source and the reason; html is code; the switch reaches a Thread that is open.
mod visual_html_card;
// The pill `Comment` of a page that has no web view to point at asks for a part of the newest picture of the Thread, or says why it cannot.
mod visual_comment_fallback;
// A table of a CSV block that has more columns than the pane has room for goes sideways, and says so, so that the swipe of the tab list is not begun over it; a short table does not.
mod visual_table_sideways;
// A table in the words of an answer that goes on past the pane (the library draws it) has the soft edge of a block of code where it goes on; one that fits has none.
mod prose_table_edges;
// A visual that is drawn live, with a stand-in for the web view: its view, its height, the line of what was refused, the page that stops answering, the most views a window keeps.
#[cfg(target_os = "macos")]
mod visual_html_live;
// A finished helper of Claude Code has the chip `Transcript` as omp's has, and what it reads of the helper's file stands in the card (b2854).
mod claude_helper_chip;
// A choice of many that omp 19.0.0 asks as a list of ticks is one card of the Thread: the ticked offer opens ticked, a row for words, one button that sends all of it.
mod ask_omp_ticks;
// A plugin's scene in a window: its layers from the plugin's own folder under the room, the spring, the still picture, the dissolve and the narrow pane (b2699).
mod scene_paint;
// The one row's two round buttons stand as far from the card's two edges as each other, and the strip over the field begins on the row's two axes; the stacked card keeps its eight (his A1037g).
mod one_row_axes;
// The rows of work in two levels as Cursor's are: the verb in the quiet ink, the thing in the faint one, a word space between them, and the chevron right after the words of a row (his A1038a).
mod rows_two_levels;
// The edge of the field and of the box that edits a message while the keyboard is in them, as the window paints it: the resting edge one step firmer, one point wide, the same line in both, never the ring (his A1037a, A1037b).
mod keyed_edge;
// The box that edits a message as the field's twin: its row of the field's own controls (the `+`, the model's chip that works, the voice, the round arrow), no Cancel, and a press away (his A1037b, A1037f).
mod edit_box_twin;
// The chip of the model in the box that edits a message WORKS: a press opens the field's own menu, a choice sets the Thread's model, and the answer is asked of it (his A1037f).
mod edit_box_chip;
// The card of a command as Cursor's is: the row says the agent's words (`Ran <purpose>`), the card holds the command whole after a `$` and the output under it in one box (his A1038a).
mod command_card;
// The code that a command ended with is a line under what its box scrolls and no word of its row; a command that printed nothing but a code opens to that line.
mod command_exit;
// A command at work that has printed something opens to its box whether or not its agent said what it is for (the row of a command that said nothing was the one that did not open).
mod command_opens;
// The composer's numbers: the one row of 40, the model's chip, the four round buttons as one disc of 24, the 8 over the first line, a field that grows to three quarters of its pane (420 at most) and the line under it at 20 (his A933e, A964e, A1028, A1037g, A959).
mod zone_s13_numbers;
// Where a sign-in goes when the page that the agent opens ends in a code: the line under `Sign in` of an agent that signs in at the terminal, the pill that offers the terminal while another agent signs itself in, and the pane that is the sign-in's while the line runs (the owner's words of 2026-11-21).
mod sign_in_way;
// The chip of the model says its name by the room that the row has: whole in a wide row, cut at the room in a row that has less.
mod chip_room;
// Two models of one name on two routes, after one of them is chosen: what a narrow chip reads, the line that the Thread keeps, the rows of `/model`, and the way back.
mod twin_routes_window;
// The keys that format the words of the field: one step of undo each, the words that were marked stay selected, and nothing happens inside a block of code.
mod format_keys;
mod format_bar_window;
// The keys of the field with the caret in a block of code: Return keeps the indentation and sends nothing, Command and Return sends, Tab puts lines in and out.
mod code_keys;
// What the agent is told of a formatted draft and what the field holds while it is formatted: exact bytes, twice, Undo and Redo, chips, a long paste, a saved draft.
mod format_exact;
// A command that was typed (`!ls *.md`, `/model fast`) is run as it stands: no bar over it, no mark from a key, no link from a pasted address.
mod format_literal;
// The bar over selected words in a wide, a narrow and a low window: inside the window, and covering none of the selected words.
mod format_bar_room;
// Lines pasted into the draft, and a draft that came back: the same bytes, one step of undo, nothing of it taken away.
mod format_paste_restore;
// The commands of the field's formatting and an address pasted over selected words, while an input method has letters marked in it: nothing is written into the letters, and the commands are what they were once the letters are picked.
mod format_while_composing;
// A selection that ends where a mention ends is formatted without taking the space that ends the mention.
mod format_chip_edge;
// The draft drawn as what it says (needs the text field's `kit-styles`): the caret and the keys that go by a letter, what Backspace, Delete, Copy and Cut take, and an input method that is let alone.
#[cfg(feature = "kit-styles")] mod draft_styles_keys;
// The picture of a page that the agent took, under its answer when the row that took it is in a shut run, and nowhere else.
mod page_picture;
// The models that the person left out of an agent's list of models (`[model_hidden]`): no row for a hidden model, and the model in use keeps its row.
mod model_hidden;
// The chip of a server that the Thread names is offered while something listens on its port, and a server that has stopped does not keep it (b2653).
mod server_chip_listens;
// The numbers beside the rows of a change that came with an exact patch, and no gutter for a change that came as text (b2200).
mod diff_gutter;
// The words of a message of his that is open, as a box that scrolls its own lines, with its soft edges and its foot (b3259).
mod user_open_box;
// The offer to compact a quiet Thread that holds a lot (b2837): one card over the field, `Compact` says `/compact` once, `Not now` says nothing, and either answers that quiet only.
mod compact_offer;
// The row of the ring's tray that compacts presses the name that the agent compacts by: `/compact`, or `/compress` for an agent that has only that.
mod compact_word_door;
// Where an agent said that it compacts by itself, in the ring's tray: two rows and a hairline where it said so, and nothing where it did not.
mod auto_compact_tray;
// What stands in the way of the tray's buttons, said in the tray and in the Thread, and a press that is asked of the Thread again when it is made and not sent twice.
mod compact_blockers;
mod foot_cards;
// The keyboard among the lines that wait: Up from the field, the arrows, Escape, Right, Command-Backspace and Enter, through the window's own keymap.
mod queue_walk_keys;
// The key back from the field of a Thread, Option-Shift-Tab, which goes to the stop before the field whatever the agent lists (b4180, his A1131b).
mod field_back;
// The box that the Link button opens for the address when none is copied, in the bar's place with the keyboard in its line, and the paste of an address over selected words (b3279).
mod link_editor;
// The box of a link puts its link on the words it was opened for and on no others: words that came into the draft while it was open moved the place that it remembers.
mod link_box_moved_words;
// Return in a list of the field: Shift and Return (and Return where Command and Return sends) begin the next item as one step of undo, and the key that sends still sends (b3280).
mod list_continue;
// Backspace at the very start of the field takes back the last chip of the row over it when the field is empty, one for each press, and not the repeat of the key that emptied it (b3281).
mod backspace_at_start;
// A mention chosen from the list of an `@` is one chip in the words with the same words in it: the caret takes it whole, one Backspace or its x takes it out, the card of the file stays (b3282).
mod chips_in_the_words;
// A double click in the field takes the word under the pointer whole, in a Greek, Hebrew, Arabic or Armenian word as in a Latin one.
mod double_click_word;
// A command or a skill chosen from the list of a `/` is one chip with a slash before its name and the same words in it; the window's own commands act at once and leave none (b3283).
mod command_chip;
mod isolation_existing;
// A message of his of more than 100,000 characters is not laid out: its card is one line that says so, with no cut and no box that edits it (b3260).
mod user_too_long;
// A sent message dims while another is edited or going back is asked, and the lights are back under the pointer (b3261).
mod user_dimmed;
// The message whose turn runs has a spinner in its corner that gives way to Stop under the pointer (b3262).
mod user_busy;
// `Expand` under a table of an answer opens it as large as the Thread lets it (b3264).
mod table_big;
// A file that an answer names in code is a chip (b3265).
mod file_chip;
// A press on a link of the Thread's words asks first, `Open external link?` (b3266).
mod link_ask;
// A link whose destination is a path of the folder shows the file, as a chip of the same path does.
mod link_to_file;
// `Add to the Thread` in the menu of a link to a file and of a file chip (b3267).
mod add_to_chat;
// `Open with TITLE` in the menu of a file chip asks the window for the file that the menu was opened for.
mod open_with;
// The two ways of setting the calls that Cursor has beside `Grouped` and `Every call`, as a window draws them (b3269).
mod calls_density;
// The card over a shut search, fetch or search of the web: what the call found, as a short list (b3270).
mod results_card;
// The menu of a call's row: the lines of a command (b3271) and of a call of a tool of a server (b3272).
mod row_menu;
// The click that only brings the window to the front puts no caret in the field and lets go of no selection there.
mod first_click;
// A press on the head of the card of a turn's changes opens what changed in every file that it lists, and the next press, with each open, puts them all away.
mod fold_all;
// What Send now on a line that waits tells the program, by the choice `queue_send_now`: a stop and a send unless the settings say steer.
mod queue_send_now;
// A link that takes the commands of one press one by one and refuses the one that its rule names, for the tests that need the failure between two commands.
mod link_rule;
// A queued message or the goal taken into the field to be changed: the banner and its Cancel, Escape, Send keeping the place, the words of the empty field (b3285).
mod edit_session;
// A line that a worker on another Computer has the Manager's Thread typed waits in the strip behind a turn and is a row of the conversation once its turn begins, while a queued message is changed.
mod relay_notice;
// A queued message taken into the field to be changed shares nothing with the draft that stood there: its own words and files, and the draft whole afterwards.
mod queue_edit_apart;
// The listening strip over the field while dictation is on: its chart, its words and the three buttons that end the talk (b3286).
mod dictation_bar;
// Where the words of a dictation go in the field: where the talk began, carried over what is written meanwhile, or kept over the field for the person to put in.
mod dictation_seat;
// The corrected words in a Thread: put in when the words are written, left alone in a command, code and kept words, and the offer to keep a word that the person put right by hand.
mod dictation_terms;
// The listening strip over the field of an empty Thread stands where the row of the folder and the place stands: it is the one owner of that place while it is up, and the row is back after.
mod dictation_over_room;
// The pencil on a thumbnail of the field asks for the sheet of the picture for drawing on it, and the copy takes the picture's place (b3284).
mod picture_markup;
// The switch for the grey prediction of what is written next (`suggest_next`): a Thread made under a file that turns it off has none in its field, no quiet Tab key, and a Tab that puts nothing in.
mod suggest_switch;
// Which cards stand over the top of a Thread (`sticky_prompt`, `sticky_todos`): the card of the message that the Thread is at, and the drawer of the to-dos; a file that turns one off has none of it.
mod top_cards;
// The size of the words of a Thread apart from the window (`thread_text`): the agent's words a step smaller or larger, their rows as tall as the words are.
mod text_size;
mod tips_line;
// The tip of the chain in the foot says one part more where the folder is on a branch that the agent of the Thread never worked on (b3382).
mod branch_unworked;
// A call of computer use as a row of its own: the verb, the caption of its picture and where the pointer was (b3377).
mod computer_row;
// `/shell LINE`: the line is asked of the agent in words, the name alone keeps itself in the field, and a turn at work is not put to it (b3392).
mod shell_command;
// The two chords of the field that Cursor's Composer has: the next level of how much the agent thinks, and the menu of the access (b3291).
mod field_keys_press;
// The way out of a failed turn that wrote something has Continue beside Try again, and one that wrote nothing has Try again alone (b3290).
mod failed_card_continue;
// `Checkout {branch}` on the line that says the folder is on another branch than the Thread: the press, the three choices where changes stand in the way, and what the Thread says (b3288).
mod branch_checkout;
// Enter on a line that waits for the agent to come up: it answers what the line waits for, tells the program nothing, and the line goes once when the agent is up.
mod queue_walk_held;
// A chip comes back as a chip: in a draft that was saved and in a message that the arrow up brings back (b3834).
mod draft_keeps_chips;
// The card over the row of chips takes a press on it for itself: no message that lies under it opens (b3889).
mod foot_card_press;
mod foot_card_press_beside;
// The two keys that step what an agent has a list of from the field: Shift-Tab for the mode, Shift-Command-/ for how much the model thinks (b3576, b3589).
mod key_steps;
// The three keys that switch what the footer shows from the field: Option-P the model, Option-T how much it thinks, Option-O fast mode; only where the agent lists the thing.
mod model_keys;
// What `Explain a shortcut` asks of a Thread, in the states that change where a press goes, against what the press then does.
mod key_reads;
// Shift-Tab in a Codex Thread turns the plan on and off, as Codex's own screen does, and asks for no other setting.
mod codex_plan_key;
// Find in the plan: the steps of the open plan that say what the Thread's find looks for are lit (b3569).
mod plan_find;
// The chip that says the branch is marked, and dims, while a switch of branch runs in the Thread's folder (b3413).
mod branch_busy;
// Escape where the find is open over the plan: it shuts the bar, from the field and from the card that asks, and is then not the stop of the agent (b3570).
mod plan_find_escape;
// The next match of the find goes on through the steps of the plan's card over the field: Enter in the bar, Command-G and F3 (b3571).
mod plan_find_next;
// The previous match goes back the same road: Shift-Enter in the bar, Shift-Command-G and Shift-F3 (b3655).
mod plan_find_previous;
// The plan of the card that asks to approve it, as the Markdown it was written in: the word in the head of the card and its key (b3657).
mod plan_source;
// Shift and Return on the card of a permission is `Always allow`, once the keyboard was used in the card, and its button says the key (b3605).
mod ask_shift_return;
// Command and Return on the empty field keeps all the changes of the turn that ended, after the plan and the queue that the field already has (b3611).
mod keep_all_key;
// Shift-Command-I edits the message of the person that is nearest, where it is in sight or the answer in sight is its answer (b3594).
mod edit_nearest;
// A choice of several that is sent with nothing ticked sends the empty list; a choice of one and the keys are as they were.
mod ask_empty_ticks;
// The character that AltGr types ticks no row of the question that waits and goes to the words of the message; Control and a digit still tick the row.
mod ask_altgr;
// A choice of several that the agent gave a least number of ticks for (`minItems`): `Continue` is off until that many are ticked.
mod ask_min_ticks;
// The card of the windows that the agent looks at while it works with a computer (his A1105): what the Thread hands it of the conversation, and what it draws of it.
mod computer_card;
// The panel of omp's own side question (`/btw`, b2395): what the card sends to omp and shows of its answers, and that the card of a side is what it was.
mod btw_panel;
// A Task that has cost its budget: the agent is stopped once, one card over the field says so, nothing is sent until `Add` gives the Task room, and what was added holds for the Task (b1721).
mod task_budget;
// The result of a tool of a server that is JSON: a tree whose entries open, its first level open at rest, and nothing folded that is not one object or list (b1695).
mod json_fold;
// The right-click menu of the field: the guesses of the dictionary for the word at the cursor, `No Guesses Found`, and the field's own lines under them (b1695), with the lines under the words off.
mod spelling_menu;
// The card of the agents while it stands (his A1116): the strip does not draw the chip `Agents N`, the head of the card is its name and its press shuts it, and the chips that stay do not move.
mod agents_card_without_chip;
mod agents_chip_settles;
// The field of an old Thread while it loads (his A1115): its box, its caret, its keyboard and its words are what they were in every frame, and nothing stands over it unless a question must be answered.
mod field_kept_while_loading;
// What a screen reader finds in the Thread's window: a role and a name on each row, the line of a run that says whether it is open, the status of the work, and no box moved.
mod screen_reader_rows;
// The spell check of the field: the lines under the words that the dictionary calls wrong, the word that is being typed, and a chosen word of the menu that reaches the field.
mod spell_check;
// The run that an agent keeps with `cursio workflow` (b2778), in the card of the agents over the field of its Thread: its chip, its row with the phases, Continue and Stop.
mod family_run;
mod wheel_pad_at_rest;
// The background tasks of the agent as rows of the tray: named under the programs, the agent's own Stop only where its frame said it takes one, and a press that tells which task (b4762).
mod tray_tasks;
mod tray_task_doors;
// The first rules file of a project: in the empty Thread of Codex or Gemini CLI, where the folder has none, the line under the field offers it, and a press sends one plain message (b4769).
mod rules_offer;
// The pills of the row over the field are stops of the Tab key (b4460): reached by Tab, opened by Enter, and a press of the pointer leaves the keyboard in the field.
mod foot_chip_stops;
// A Thread on another computer draws no chip of files to attach: the paths its agent named are of a disk that this window cannot read (b4839).
mod files_chip_remote;
// What one drop or pick of files leaves out is told: the files with no room in one line, a long run of refusals by name for the first few and counted after, and no more path pills than a message holds (b4924).
mod attach_limits;
// A move of a line of the queue tells the program the line's words with its places (b4841).
mod queue_move_words;
// The list of offers stays as the person has it while it is read again: the arrow, the row that a press takes, and the skills of another folder or agent (b4844).
mod offer_list_steadiness;
// A file that does not go along with the message is told, not skipped: one that is gone and one that the message has no room for (b4846).
mod attach_says_why;
// A file of a kept draft that is gone is not put back as a chip of no size (b4846).
mod draft_gone_file;
// The Stop of a helper that its agent stops by the helper's own session (the unified Cursor Agent): drawn, pressed once, and `Stopping` until the agent says the end.
mod helper_stop;
// The chips of a draft that Control-S put aside are saved with its words and come back as chips.
mod draft_stash_chips;
// What the list of the helpers remembers between frames: `Clear` and the helper that works again, `Stop all` and the confirmation that belongs to the helpers it was asked about.
mod helper_list_memory;
// The card of a failed turn on a bad day: Try again beside Sign in once it was pressed, and Copy details where the service gave no id.
mod bad_day_cards;
// A picture over the most is weighed before it is written to the disk, and refused in words.
mod paste_picture_weighed;
// A file that is there and cannot be opened is told with why and does not go along.
mod attach_unopenable;
// One file is one file however its path is written (the case of its letters, `\` or `/`, the `\\?\` in front), and the chip of the words that an agent wrote for it attaches it once.
mod attach_spellings;
// The files that `@` names: the list is read again when it is old, and it is what the ignore files and the package folders leave in.
mod at_list_refresh;
// What a Thread looks at on the disk to draw itself and to make its `@` list is asked away from the thread that draws (`stuck_disk`), and the files of a folder are read once for all the Threads in it (`shared_index`).
mod disk_looks;
// The files that the words of a Thread name, on a folder that is slow and not silent: one moment is waited for it, the chips come when it has said, and typing and the wheel wait for none of it.
mod links_responsive;
// The same files on a share that answers long after the Thread has stopped looking for it: the Thread is drawn when it answers and not at the next key, the folders that the agent has besides its own are heard and a folder that the Thread has left is not, and the reader stands where he stood.
mod links_late_return;
// A draft whose file is in a folder that stops answering: the keys and the frames wait for none of it, nothing is said of a file that the disk did not say, and the words and the other files are kept.
mod attachment_stall;
// A message that waits for its moment, with a file in a folder that stops answering: the tick, the frames of its card and the press on `Send now` wait for none of it, and the files that answer keep their say.
mod later_stall;
// `Edit` of a message that waits for its moment and `Put in field` on the card of a message that may not have arrived, with a file in a folder that stops answering: the press is turned away with the file named and changes nothing, and the same press after the folder is back puts all of it once.
mod later_edit_stall;
mod shared_index;
// Words typed on the page of a new pane that has no agent to give them to are kept in the field of the Thread.
mod start_page_words;
// Backspace, Delete, Left and Right take a whole letter where it is made of several chars (a family of emoji, a flag, an accent of its own).
mod composer_whole_letters;
// What a key costs in a Thread of many rows while an answer is written into it: measured by hand (`--ignored`), never pinned.
mod typing_big_thread;
// Command-A after a click in an answer takes the words of that answer and no other, and takes nothing of the Thread from an empty field.
mod select_all_words;
// The words an edited message says again and the question typed in the card of a side keep the indent of their first line, as a message does.
mod indent_kept_again;
// The menu of an answer copies the words as shown and, on a line of its own, the Markdown as it was written; the copy at the end of a stopped turn gives the words of every answer of it.
mod copy_forms;
// A run of messages picked from the menus of its two ends and copied as Markdown, after a card that shows it: both orders, one message, a message that goes or changes, an answer that is still written.
mod range_copy;
// The page of Node.js, pressed on the card or the band of a Thread whose Node.js is missing, opens where a link of the Thread opens.
mod node_page;
// The words that the find looks for are lit in the answer, place by place, and the count of the bar goes by places.
mod find_words;
// A drag inside a block of code selects its lines, and the pill of the block stays.
mod code_lines_picked;
// A helper at work that said nothing for ten minutes is quiet on its card and its row in the list, and a word of it ends that.
mod helper_quiet;
// The note of a folder that macOS keeps from the app has one button that opens the pane of Files & Folders, in a Thread on this Mac and in a window of either language, and no other note has it.
mod closed_folder_note;
// ⇧⌘V over a megabyte or ten thousand lines keeps the words as a file the first time and puts them in the field the second.
mod paste_big_as_text;
// The files that are open in the window are the first that an `@` names.
mod at_open_files;
// A selection that the mouse drags in the field is made of whole letters when the button is let go, wherever it is let go.
mod composer_drag_whole_letters;
// After a message is sent, a turn of the hand moves the rows by what it turned, an answer that grows below moves no row of a reader who went up, and the card that sticks moves none.
mod send_and_wheel;
// The empty field under a permission that waits says which keys answer it, until the keyboard has been used in the card; Return in the field still answers nothing.
mod permit_field_words;
// The words of an answer in the window against the words that Copy and Find read: each shape of Markdown, and answers made of them at random.
mod words_of_shapes;
// A selection of words held against what goes on round it: the newest answer that is written, a double press in a long line, Copy while an answer comes into view, Escape and Stop.
mod selection_held;
// A helper that is at work when its turn is over keeps the beat of a second for its quiet notice, and the beat ends with the helper.
mod helper_beat;
// The scene of a recording in which the content of the Thread jumped: an answer with a table and a paragraph after it, said a few words at a time, the way back up, the pointer over the table. The rows stand in the same places wherever the pointer is.
mod table_scene;
// A sheet over the Thread is painted over the cards of its foot (the notice of the cache, the offer to compact), and a press on a way of such a card lands on the sheet.
mod sheet_over_foot;
// The header of a helper's card and the head of the to-do tray are buttons that tell a screen reader whether they are open, and a press turns them.
mod folding_headers;
// What a person types, pastes and composes into the field, put through hard input: odd texts, a megabyte, a cancelled composition, words too long to send.
mod composer_inputs;
// The Thread while the agent writes and the way back to the latest pressed in the middle of it: no decision changes and no row moves on a tick of the stream, and a press ends on the end and follows it.
mod arrow_stream;
// The name of the agent that a call of one agent to another is for opens its pane while the pane is in the window, and is words when the pane is gone or the call made none.
mod agent_deed;
// A key of the field that finds nothing to do (the model's menu where the chip has none) says why in a note of the Thread, and does not go quiet.
mod key_says_why;
// The Thread keeps the reader's place while an agent works, for every change of height that can come while he reads and every place he can be in.
mod stays_put;
// The page keys, Home, End, the keys between messages and the way back to the latest in a Thread that is longer than the rows its list is built from: the rows before them come over the reader as he goes.
mod long_keys;
// Stand-in Threads of a hundred to six thousand four hundred turns, told as a session that is loaded tells them: what each holds, and the same history each time.
mod long_thread_tests;
// What each step of the window costs in work, counted at each size of stand-in Thread: the allocator, the rows the list is asked for, its changes and the notices given.
mod long_thread_counts;
// What one more row or one more word costs the Thread, as a law of counts: the same in a Thread of any length.
mod long_thread_laws;
// A row that the person opened is open again when the Thread is told again in a new window, once the conversation is there, and shut again when he shuts it.
mod open_rows_restart;
// The card's shape against the rows that the kit's text area really laid out: a sentence typed a letter at a time at six widths is a row only while the kit has it in one row, and never has a scroll bar of its own while it may grow.
mod field_follows_kit;
// How long the window's thread is held by a Thread that holds a great deal: twenty thousand rows, five megabytes of one message, a table, a block of code, a tool's output (a tool for the tables).
mod big_cases_hold;
// How a very large message enters a Thread, stage by stage (a tool for the tables).
mod large_message_intake;
// A long answer is drawn row by row from the entry that the Thread made, and no row reads all of its words again.
mod long_answer_draw;
// `Restart agent`: the `/restart` line, and the door of the pill of a Thread whose server is gone, are the one press (`restart_agent.rs`).
mod restart_agent;
// A photo dropped, picked or pasted as a file goes to the agent as a picture it can read: judged by what is in it, a TIFF or a BMP made a PNG once, a refusal said in one line (`photos_as_pictures.rs`).
mod photos_as_pictures;
// The card that sticks to the top of the Thread and the end of the answer stay as they are in every frame while the list is walked, opened and shut, and while an answer streams (scenes read by the detector of flashes).
mod pin_scenes;
// Option and a key that makes a letter of the layout (the `ó` of Option-O on an Irish keyboard) is the letter in the field, and the keys of the Thread that Option makes keep the signs of a US keyboard (`option_letters.rs`).
mod option_letters;
// A frame of a Thread gives back the pictures that were drawn from bytes a while ago and are over the room (`picture_cache/bytes.rs`).
mod pictures_given_back;
// What a Thread of screenshots holds after the reader has scrolled up through it and when the window is at rest: a measure to read, run alone (`pictures_idle_memory.rs`).
mod pictures_idle_memory;
// The screenshots that a Thread gives back once its list has been still, and the ones it keeps; a reader who turns back; the system's word (`pictures_far.rs`).
mod pictures_far;
// The thumbnails of a Thread and the card over one are held at the size of their box and not of their files, and two files of one name in two folders are two pictures (`thumbnails_fitted.rs`).
mod thumbnails_fitted;
// What the draft of a Thread is on the disk after quick edits, a clear, a draft put aside and a close before the pause in the typing is over (`draft_order.rs`).
mod draft_order;
// A pick of photos from a folder: each is judged by what is in it, one that needs no making goes as the path that was picked, one that is taken away or changed before it is made is refused in a line, and the message carries what the chips hold (`photos_picked.rs`).
mod photos_picked;
// The row that stands over the first row of the Thread's list, in the band that the list's padding leaves at the top of its box, is told where the list puts it and no other row is (`band_rows.rs`).
mod band_rows;
// A draft put aside, or under a queued message that is changed, and a reply beside it with more files than a message carries between them: what a restart brings back (`draft_apart_restart.rs`).
mod draft_apart_restart;
// Two Threads that went back to one session, each with its own words and file: what a restart gives each (`shared_session_draft.rs`).
mod shared_session_draft;
// «Insert text» on a skill of the `/` list: its words go into the field to be changed, or the Thread says why not (`skill_text.rs`).
mod skill_text;
// Lines that wait, picked to be combined into one and split apart again: the pointer and the keys, what is asked of the program by name, and what the field and the other lines keep (`queue_join.rs`).
mod queue_join;
// A block of an answer that a plugin draws, in a Thread: its source while it is being said or was never closed, asked once when whole, the drawing in place of the code and the code again when the plugin goes, the keyboard on Source and the exact copy (`plugin_blocks.rs`).
mod plugin_blocks;
// A message that a plugin draws with a tree, and the cards of its blocks: the same cards while the answer is said to its end, told again, drawn by another plugin or by none, and opened again (`plugin_messages.rs`).
mod plugin_messages;
// `Make an automation…` in the menu of a message: the line is on what the person typed and on nothing that someone else wrote, and a press hands the window the words (`automate_menu.rs`).
mod automate_menu;
// What the Thread tells the sheet that edits a look of its parts: the words of an answer are the text of the look, in the answer that is one row and in the one that is a row for each block, and the card of a failed turn keeps its colours (`sheet_marks.rs`).
mod sheet_marks;
// The gear of the strip of a spoken conversation: it stands beside End and nowhere else, makes nothing taller, opens its menu with the pointer and the keyboard, and a pick or Escape leaves the draft, its caret and the keyboard where they were (`call_gear.rs`).
mod call_gear;
// A command that was listed under the last row when the Thread is told again in parts: it is listed again as the telling ends with the time it was first seen, a command of another turn, session or agent is counted from when it is told, and Back gives the keyboard to the bar of the find (`command_retell.rs`).
mod command_retell;
// An input method over a draft that holds marks and pictures and over a queued message that was taken back: the exact words of every step, the chips whole, Undo, and a send that the link did not take (`compose_recall_retry.rs`).
mod compose_recall_retry;

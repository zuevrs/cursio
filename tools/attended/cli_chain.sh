#!/bin/bash
# The tool's own command, `cursio screen attended`, from what the Thread tells its agent of it to a stand-in window, as unit tests in a profile of its own: the briefing that names the command
# and says nothing is lent before the person's yes, the contract that `--help` prints, the program of a pane that calls it (from the Go to a press, the window that is the Thread's own, the
# person's pause and own input, the Stop and the revoked leave), the person's WORDS, said or typed, which the Thread's screen control hears and tells the Thread of (before the Go, after a
# Stop or a window that is gone, a refusal, words that wait for the person's hand, another Thread's words) and the refusals that keep a yes to what it was given for (the same place filled by
# another element, an answer that is not to the question, everything or a part selected and then deleted or written over, by the delete keys, the control keys of a text field, a cut or a paste, a secret field, the Stop) and the folder of the pictures. Everything outside the code under test is a stand-in: the screen is one sample window
# kept in memory, the agent's adapter is a stand-in, the controller is the test rig's, and the programs of the panes are shells that the tests keep. No app window opens, no real agent runs,
# no microphone is opened, nothing is captured or typed, and the person's own door is never looked for: `CURSIO_HOME` names a profile of this run's own, and so does `TMPDIR`.
# The joined recovery (`screen::attended_host::relay::new_build_tests::recovery_tests::` and `workspace::attended_front_tests::`) runs the real strip, station, bridge, guard and controller over
# made-up windows (three builds of one made-up program, for the recovery): the Go in the Thread is the only way in, the right to work and the yes to one step are the person's, a stop leaves a
# late call no way through, and a Go for a window or a screen takes the place of a share. What it shows is what the chain does with made-up windows; no window of this computer is reached by it.
#
# Usage: bash tools/attended/cli_chain.sh [OUTDIR [BINARY]]
#   Run it in a checkout of the commit to be tested, on a computer that builds test programs. It builds and runs the tests named below (the offscreen shape, `cargo test --locked --release`); a
#   filter that matched no test is a failure, never a pass. OUTDIR gets the tests' own output (`tests.out`) and the command's lines (`binary.out`).
#   BINARY, if given, is a built `cursio`: its own `screen attended` is then run against an empty profile, to show what a program of a pane sees where nothing answers (status 2 and the words),
#   what `screen attended --help` prints (status 0, the contract, and no door looked for) and that any other word is refused.
set -u
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
OUT="${1:-$(mktemp -d /tmp/cursio-cli-chain-out.XXXXXX)}"
mkdir -p "$OUT"
OUT=$(cd "$OUT" && pwd -P)
BIN="${2:-}"
T=$(mktemp -d /tmp/cursio-cli-chain.XXXXXX)
T=$(cd "$T" && pwd -P)
mkdir -p "$T/home" "$T/tmp" "$T/empty"
pass=0
fail=0
ok() { echo "ok   - $1"; pass=$((pass + 1)); }
no() { echo "FAIL - $1"; fail=$((fail + 1)); }
# What a program of this run is told of the person's own things: nothing.
clean() { env -u CLAUDE_CONFIG_DIR -u CODEX_HOME -u CURSIO_PANE -u CURSIO_SOCK -u CURSIO_BIN -u CURSIO_SCRIPT CURSIO_CONFIG=/dev/null CURSIO_PERSIST=0 "$@"; }

# The chain: what the Thread tells the agent (`briefing::`, the field and the note of the first turn), the command and its contract, its door, the relay and its word of who calls, the station, the
# strip's questions, the window's own side of the Go and the Stop, and the person's words through the Thread's ears (`shell::call::ears::`, `screen_heard`).
NEW="the_command_takes_no_words a_program_of_a_pane_looks_is_not_let_work_until_the_person_says_yes_and_reaches_nothing_after_the_stop \
the_command_reaches_the_window_only_from_the_pane_of_the_thread_that_was_lent_it the_persons_pause_refuses_the_press_that_worked_a_moment_before \
the_persons_own_input_pauses_the_press_and_a_revoked_leave_closes_the_door_for_it the_command_says_so_when_nothing_answers_at_its_door \
help_prints_the_tool_as_it_is_offered_and_asks_nothing help_says_what_is_refused_and_what_each_status_means_and_names_nobody any_other_word_is_still_refused_before_anything_is_read_or_spoken_to \
only_the_agents_that_window_control_is_offered_to_are_told_of_it_and_the_list_is_the_hosts_and_stays_as_it_was the_fact_comes_after_the_tools_before_the_rest_and_a_switch_does_not_take_it_out \
the_words_name_the_command_and_the_yes_in_the_thread_and_lend_nothing \
an_agent_that_window_control_is_offered_to_is_told_of_it_by_the_way_its_card_says_and_no_other_agent_is the_field_says_it_once_after_the_tools_and_in_the_same_bytes_every_time \
before_the_go_every_word_goes_on_and_the_thread_is_told_nothing a_stop_is_taken_and_told_once_and_after_it_or_after_the_window_is_gone_the_words_go_on \
words_that_cannot_be_done_go_on_with_the_reason_to_be_told_and_a_stop_is_still_taken words_that_wait_for_the_persons_hand_are_taken_and_told_with_what_they_wait_for_and_work_nothing \
what_another_thread_says_is_nothing_to_the_thread_that_was_lent_the_window what_a_thread_that_is_gone_from_the_pane_heard_is_not_told_to_the_one_that_stands_there_now \
nothing_said_and_talk_to_the_agent_leave_nothing_to_be_told \
words_that_went_on_leave_no_line_and_words_that_were_refused_say_why_and_are_not_taken words_that_were_taken_say_what_came_of_them_and_words_that_wait_for_the_persons_hand_are_taken_too \
what_a_yes_is_kept_for_tells_what_the_element_is_and_not_only_where_it_was_pointed_at an_element_is_told_apart_when_it_has_a_kind_or_a_name \
a_yes_to_delete_is_not_spent_on_send_when_a_new_layout_puts_send_where_delete_was the_yes_to_delete_is_kept_for_delete_when_the_layout_comes_back \
an_element_that_was_not_told_at_all_is_not_put_to_a_yes_and_nothing_is_done_to_it a_yes_to_one_delete_is_not_spent_on_another_that_takes_its_place \
a_yes_is_no_use_when_the_same_place_now_holds_a_secret_field keys_that_select_everything_and_then_delete_are_a_delete_and_each_half_alone_is_not \
everything_selected_and_deleted_in_one_action_asks_and_is_done_once_for_each_yes a_select_all_and_then_a_delete_in_a_request_of_its_own_asks_for_the_delete \
the_yes_to_the_delete_empties_the_field_once_and_the_next_delete_is_text_again nothing_that_is_done_between_takes_the_selection_away_but_the_keys_that_remove_it \
a_selection_stays_the_windows_after_the_lease_that_made_it_and_not_in_another_run_of_the_app a_secret_field_refuses_every_form_of_it_with_a_yes_or_without \
everything_selected_and_deleted_asks_the_person_and_no_key_reaches_the_window_unasked a_secret_field_is_never_emptied_with_a_yes_or_without \
stop_takes_the_question_and_the_yes_of_the_delete_back stop_takes_the_yes_back_whatever_the_layout stop_takes_back_the_yes_to_empty_a_field \
the_folder_of_pictures_is_looked_at_again_for_every_picture_and_one_that_was_taken_is_refused the_temporary_folder_is_used_in_the_places_that_were_looked_at_and_in_no_other \
where_the_element_stands_is_part_of_what_a_yes_is_kept_for a_yes_is_not_spent_on_an_element_of_the_same_kind_and_name_that_stands_elsewhere \
a_yes_is_spent_once_on_the_element_that_stood_where_it_was_asked_when_nothing_moved \
a_yes_is_for_what_the_policy_said_it_does_and_not_for_the_same_thing_said_to_be_graver a_yes_is_spent_when_the_policy_asks_in_the_words_that_it_asked_in \
a_no_after_a_yes_that_was_not_yet_used_takes_the_yes_back_and_the_agent_is_told_no \
keys_that_write_over_everything_selected_are_a_delete_and_the_same_keys_without_a_select_all_are_not keys_that_write_over_everything_selected_ask_and_are_done_once_for_each_yes \
text_typed_over_everything_that_an_earlier_request_selected_asks_as_a_delete_does_and_is_done_once_for_each_yes \
text_with_a_return_typed_over_a_selection_is_asked_about_as_the_graver_thing \
a_selection_holds_no_typing_against_it_in_another_run_of_the_app_or_after_a_delete_took_it_away \
keys_that_write_over_what_an_earlier_request_selected_ask_too_and_end_the_selection_when_they_are_done a_secret_field_is_never_written_over_with_a_yes_or_without \
an_answer_that_is_not_to_the_question_asked_is_not_taken_and_the_right_one_is_taken_once an_answer_to_a_question_that_another_took_the_place_of_is_not_taken \
a_question_is_taken_back_by_stop_and_the_answer_that_comes_late_is_not_taken a_no_that_comes_after_a_yes_that_was_not_yet_used_takes_the_yes_back \
an_answer_to_a_screen_that_has_changed_or_to_a_question_that_ran_out_is_not_taken the_agents_own_words_cannot_carry_the_persons_yes_to_the_policy \
a_yes_to_what_sends_is_not_spent_when_the_same_text_would_now_take_the_place_of_a_selection a_yes_through_the_guard_is_not_spent_on_a_twin_that_the_layout_put_in_another_place \
text_typed_over_a_selection_that_an_earlier_request_made_asks_the_person_and_is_typed_once_for_each_yes keys_that_write_over_a_selection_ask_the_person_and_a_secret_field_is_never_written_over \
a_motion_held_with_shift_selects_and_a_delete_or_writing_that_follows_it_is_a_delete \
a_part_selected_and_then_deleted_or_written_over_in_one_action_asks_and_is_done_once_for_each_yes \
a_part_selected_in_a_request_of_its_own_asks_for_what_takes_it_away_or_takes_its_place \
ordinary_typing_after_a_replacement_the_person_agreed_to_is_ordinary_until_something_is_selected_anew \
moves_and_copies_ask_nothing_and_leave_what_is_selected_for_what_follows moves_with_nothing_selected_and_the_writing_after_them_are_not_asked_about \
a_secret_field_is_never_written_over_after_a_selection_by_a_motion_held_with_shift \
a_part_selected_by_a_motion_held_with_shift_stays_the_windows_after_the_lease_and_is_not_another_runs \
a_selection_in_one_window_is_not_forgotten_when_something_is_done_in_another \
text_typed_over_a_part_that_a_motion_with_shift_selected_asks_the_person_and_text_after_the_yes_is_text_again \
keys_that_write_over_a_part_that_a_motion_with_shift_selected_ask_the_person_and_a_secret_field_is_never_written_over \
control_with_h_d_k_or_y_is_a_delete_after_a_selection_and_is_not_one_before_it \
control_keys_that_delete_ask_in_a_request_of_their_own_and_after_the_yes_what_comes_next_is_text_again \
control_keys_that_delete_ask_in_the_keys_of_one_action_and_are_done_once_for_each_yes \
a_yes_to_one_control_key_is_no_yes_to_another_key_that_deletes \
a_replay_of_control_keys_asks_as_a_request_does_and_a_new_run_has_no_selection_of_the_old_one \
control_keys_ask_in_the_window_that_was_selected_in_and_not_in_another_that_was_lent_between \
a_secret_field_is_never_deleted_or_written_over_by_control_keys_with_a_yes_or_without \
a_copy_and_the_moves_ask_nothing_when_something_is_selected_and_leave_it_selected_for_the_control_keys \
a_press_a_click_or_a_scroll_neither_makes_a_selection_nor_ends_one_for_the_control_keys \
the_control_characters_of_those_keys_are_not_text_and_names_of_other_systems_are_not_keys \
control_keys_that_delete_ask_the_person_after_a_selection_in_every_spelling_and_none_reaches_the_window_unasked \
a_yes_to_a_control_key_is_no_yes_to_another_key_that_deletes_and_is_used_once \
a_press_neither_makes_a_selection_nor_ends_one_and_a_button_that_says_select_all_selects_nothing_for_the_guard \
what_keys_selected_in_one_window_is_still_selected_when_the_person_lends_it_again_after_another \
what_keys_selected_stays_selected_when_the_person_stops_and_lends_the_same_window_again \
a_replay_of_a_control_key_asks_the_person_as_a_request_does_and_a_replay_in_another_window_has_nothing_selected \
control_keys_never_reach_a_secret_field_after_a_selection_with_a_yes_or_without \
no_key_and_no_word_that_stands_for_one_goes_through_the_door_to_the_window \
from_the_screen_button_to_the_next_build_nothing_old_is_kept_and_every_new_yes_is_asked_for_and_the_other_thread_is_told_nothing \
a_late_yes_for_a_step_that_was_asked_on_a_screen_that_has_changed_is_no_yes_to_the_screen_that_is_there \
a_question_about_one_thing_is_taken_back_when_the_agent_asks_about_another_and_a_yes_for_the_first_is_no_yes_for_the_second \
a_stop_while_the_person_is_asked_leaves_nothing_of_the_question_for_the_window_that_is_chosen_next \
a_yes_that_was_given_and_not_used_lets_no_late_call_through_between_the_stop_and_the_close_and_is_not_there_for_the_next_go \
a_go_that_takes_the_place_of_a_share_of_the_same_thread_closes_it_and_is_not_ended_by_its_end \
a_go_for_a_screen_that_takes_the_place_of_a_share_of_the_same_thread_lets_it_go_and_the_card_shows_the_picture"
(
  cd "$root" || exit 2
  clean CURSIO_HOME="$T/home" TMPDIR="$T/tmp" RUST_MIN_STACK=67108864 \
    cargo test --locked --release --features offscreen -- screen::attended_host:: workspace::attended_front_tests:: screen::attended_help_tests:: briefing:: \
      acp::tests::system_paragraph shell::call::ears:: chat_ui::window_tests::screen_heard:: chat_ui::window_tests::screen_typed:: \
      screen::attended_guard:: screen::attended:: screen::attended_mac::tests::the_folder_of_pictures screen::attended_mac::tests::pictures_are_few \
      outbound_tests::places::the_temporary_folder_is_used_in_the_places
) > "$OUT/tests.out" 2>&1
code=$?
if [ "$code" = 0 ]; then ok "the tests ended well"; else no "the tests ended with $code (see $OUT/tests.out)"; fi
if grep -E '^test result: ok\. [1-9][0-9]* passed; 0 failed' "$OUT/tests.out" > /dev/null; then ok "tests ran and none failed"; else no "no passing summary in $OUT/tests.out"; fi
for name in $NEW; do
  if grep -E "^test .*::$name \.\.\. ok$" "$OUT/tests.out" > /dev/null; then ok "ran: $name"; else no "did not run, or did not pass: $name"; fi
done
if grep -q 'SKIPPED' "$OUT/tests.out"; then no "a test said SKIPPED: this place does not let a program listen on a socket, so the chain was not run here"; else ok "no test skipped itself"; fi

if [ -n "$BIN" ]; then
  if [ ! -x "$BIN" ]; then
    no "BINARY is not a program: $BIN"
  else
    # No door answers in an empty profile: the command says so and ends with 2. It is given no call and no window opens.
    clean HOME="$T" CURSIO_HOME="$T/empty" "$BIN" screen attended < /dev/null > "$OUT/binary.out" 2>&1
    got=$?
    if [ "$got" = 2 ] && grep -q 'window control does not answer here' "$OUT/binary.out"; then ok "the binary's command says that nothing answers (status 2)"; else no "the binary's command ended with $got: $(head -n 1 "$OUT/binary.out")"; fi
    clean HOME="$T" CURSIO_HOME="$T/empty" "$BIN" screen attended extra < /dev/null > "$OUT/binary_words.out" 2>&1
    got=$?
    if [ "$got" = 2 ] && grep -q 'takes no words' "$OUT/binary_words.out"; then ok "the binary's command takes no words (status 2)"; else no "the binary's command with a word ended with $got"; fi
    # What an agent that was told of the command reads from it: the contract, with status 0, and no door looked for (the profile stays empty). `--help` and `-h` say the same.
    clean HOME="$T" CURSIO_HOME="$T/empty" "$BIN" screen attended --help < /dev/null > "$OUT/binary_help.out" 2>&1
    got=$?
    if [ "$got" = 0 ] && grep -q 'screen_attended' "$OUT/binary_help.out" && grep -q 'says Go in your Thread' "$OUT/binary_help.out" && grep -q 'Exit 0' "$OUT/binary_help.out"; then ok "the binary's --help prints the contract (status 0)"; else no "the binary's --help ended with $got: $(head -n 1 "$OUT/binary_help.out")"; fi
    clean HOME="$T" CURSIO_HOME="$T/empty" "$BIN" screen attended -h < /dev/null > "$OUT/binary_h.out" 2>&1
    if [ "$?" = 0 ] && cmp -s "$OUT/binary_help.out" "$OUT/binary_h.out"; then ok "the binary's -h says the same"; else no "the binary's -h differs from --help"; fi
    if [ -z "$(ls -A "$T/empty")" ]; then ok "no door was looked for or made by the help"; else no "the help left something in the profile: $(ls -A "$T/empty")"; fi
    clean HOME="$T" CURSIO_HOME="$T/empty" "$BIN" screen attended --help now < /dev/null > "$OUT/binary_help_words.out" 2>&1
    got=$?
    if [ "$got" = 2 ] && grep -q 'takes no words' "$OUT/binary_help_words.out"; then ok "the binary's command refuses a word beside --help (status 2)"; else no "the binary's command with --help and a word ended with $got"; fi
  fi
fi

rmdir "$T/home" "$T/tmp" "$T/empty" "$T" 2> /dev/null
echo "RESULT: $pass ok, $fail failed"
[ "$fail" = 0 ]

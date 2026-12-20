use super::*;

mod rows_and_slots;
mod changed_counts;
mod slash_values;
mod code_and_blocks;
mod cards_and_modes;
mod light_rows;
mod fold_failures;
mod loaded_runs;
mod perf_thread;
mod history_rail;
mod history_window;
mod prompt_index;
mod draft_read_order;
// A draft kept with a mark of what stood in front, read back with files spelled as Windows has them (drives with spaces and Cyrillic, long spellings, shares, one name in many folders).
mod draft_front_paths;
// The messages that waited when a switch broke a turn off join the Thread's own words, read the way a Thread reads them: its pane's number before the session's key.
mod waiting_carry_order;
// The same, for what the draft held: its words to the byte, its chips on the same letters, the pictures that a message placed in its words as chips at their places, and every file.
mod waiting_carry_exact;
// The same, whole or not at all: more than a draft holds, or a folder that cannot be written, is a refusal that leaves every file as it was, and the same press goes through once the cause is gone.
mod waiting_carry_whole;
mod prompt_walk;
// The Thread's words in the language of the window: the text that a const holds, a sentence with holes, a counted noun, and the names that never stand behind the language.
mod language_thread_words;
mod strip_narrow;
mod strip_levels;
mod strip_lists;
mod going_back;
mod language_thread_a;
mod pill_record;
mod latest_flight;
mod pill_by_distance;
mod thoughts_off;
mod thoughts_and_permissions;
mod suggested_files;
mod suggestion_cost;
mod hostile_fourth;
mod thread_look;
mod strip_over;
mod foot_clear;
mod foot_strip_shape;
mod tool_pictures;
mod row_look;
mod new_room;
mod new_room_glide;
mod big_turn;
mod slash_runs;
mod never_ran_calls;
mod media_row;
// Which messages a plugin that draws messages is offered, and how the rows stand with it and without it.
mod message_offers;
mod model_menu_plan;
mod models_odd_shapes;
mod form_calm_rule;
mod composer_row_rule;
// A permission profile that the agent lists as a value of its mode: its own title on the chip, no level made up for it, `Unknown` where no value is on.
mod access_profile;
// omp's approval mode as the mode of the access chip, as data (`omp_approval`).
mod omp_approval_rule;
mod cache_hint;
mod start_pill;
mod start_preparing;
mod start_seconds;
mod start_count_first;
mod start_line;
mod start_line_old_words;
mod start_waits;
mod stop_door;
mod live_line;
mod first_words;
mod recall_earlier;
mod recall_files;
mod long_line_find;
mod counts_in_thousands;
mod counted_lines;
mod one_count;
mod model_marks;
mod carried_card;
mod ask_path;
// The frames that dock above the field, and the arrival they share (build168, s9).
mod surface_frames;
mod side;
mod retrying_words;
mod hit_depth;
mod side_fit;
mod server_tool_names;
mod connecting_words;
mod mermaid_memory;
mod long_paragraph_rows;
mod said_for_draw;
mod split_by_whole_answer;
mod piece_cut_places;
mod offer_file_icons;
mod new_room_menu;
mod offers_room;
use rows_and_slots::*;
use code_and_blocks::*;
mod mermaid_copy;
mod calls_grouped;
mod foot_names;
mod live_line_stop;
mod tool_clock;
mod call_label;
mod agents_own_files;
mod plan_card;
mod waits_for_person;
mod footer_clock;
mod agent_lacks;
mod folder_words_lint;
mod folder_of;
mod head_files;
mod question_row;
mod empty_turn;
mod waits_rule;
mod head_starts;
mod paste_file_rules;
mod bar_paste;
mod head_parts;
mod model_name;
mod ask_letter_ink;
mod narrow_rules;
mod field_words;
// A thought changed to others of the same length is another row, measured again (`rows::signature`).
mod thought_rows;
mod stop_look;
mod field_corner;
mod field_working;
mod roster_row;
mod agent_open_count;
mod start_tile_forms;
mod strip_ticks;
mod strip_card;
mod forced_level_plan;
mod ran_level_plan;
mod command_exit;
mod file_drop_quiet;
mod files_row;
mod printed_call;
mod search_words;
mod todo_calls;
mod purpose_table;
mod todo_line;
mod web_search_kind;
mod web_hits;
mod plan_outcome;
mod rule_block;
mod blank_words;
mod find_answered_words;
mod math;
mod folds;
mod isolation;
mod math_layout;
mod math_typeset;
mod math_unsupported;
mod plan_door;
mod run_block;
mod git_mention;
mod ago_words;
mod dated_edges;
mod end_words;
mod closed_words;
mod stream_mend;
mod stream_marks;
mod table_items_writing;
mod writing_item;
mod count_rolls;
mod batch_line_words;
mod verb_entry;
mod say_it_once;
// The line of a wait that has gone on long: the agent that the engine says has been silent (`Event::Silent`) and the start that goes on, with the ways out beside them.
mod wait_ways_line;
mod wait_words;
mod wheel_glide;
mod wheel_native;
mod slow_frames;
mod thread_cards;
mod air_goal;
mod reflow_ease;
// The detector of a flash as logic: frames made by hand, and what `flash_frames::find` says of them.
#[cfg(feature = "offscreen")] mod flash_frames;
// The frames files of earlier runs, read again by the detector as it is now.
#[cfg(feature = "offscreen")] mod flash_again;
mod jump_glide;
mod page_keys;
mod mode_in_foot;
mod mode_mark;
mod live_line_waits;
mod native_subagent_card;
mod helper_intro;
mod helper_rows_head;
mod helpers_standing;
mod live_line_says;
mod live_line_one_line;
mod live_line_described;
mod model_tab_no_list;
// The disclosures of rows that the list lays out out of sight (b2475).
mod out_of_sight;
// The room of the line of a turn at work stands (b2503).
mod live_line_room;
// The commands that only the window has, where an agent's screen has them too (b2398): which names are doors and where they stand in the `/` menu.
mod slash_doors;
// `/exit` and `/quit` as doors (b2399): found by typing, never in a bare slash.
mod slash_exit_doors;
// `/upgrade` as a door: the update of the Thread's agent, found by typing, never in a bare slash, and left to an agent that has an `/upgrade` of its own.
mod slash_upgrade_door;
// `/mcp`, `/mcps` and `/connectors` as one door to the sheet of the agent's servers, for the agents whose card has servers that are read.
mod slash_servers_door;
// The first menu of the model on the chip of an agent with one list or with nothing to choose, where the tabs are (his A994, b2224, b2257 and b2320).
mod chip_opens_in_thread;
// The tip of the model's chip: the key that opens the menu, the level with the key that goes to the next one on its row, and the name whole where the chip cut it.
mod chip_tip;
// The words of the live line stand 1200 ms before others take their place, and a change of verb rolls in over 300 ms (b2491, his A987a).
mod live_line_hold;
// No `Writing`: the line says no word while the agent's own text streams, and keeps its room (b2493, his A987a).
mod live_line_not_writing;
// A thought with one call after it is a group line, and only a lone call is a row (b2494, his A987a).
mod one_call_group;
// The backgrounds of an empty Thread that are Cursio's own: the list, the words of the file, and a saved choice of a background that is gone.
mod thread_backdrops;
// The words and the count of the line of the agent's own in the tray (b2648).
mod tray_own;
// What stands over the field in the flow is one thing at a time, in an order (his A1146).
mod over_order;
// What the card of a window or a screen shown to the Thread's agent says before anything is given: each thing to know a sentence of its own, and only a whole screen a warning (`screen_card.rs`).
mod screen_card;
// What a share that goes on asks of the person and says once it is over, in words (`screen_ask.rs`).
mod screen_ask;
// What the screen holds for a share that goes on: its strip and its marks, where they stand and what the strip says (`screen_strip.rs`).
mod screen_strip;
// Where the strip stands among the displays when one is unplugged or made smaller, and which display a marked thing is on (`screen_strip.rs`).
mod screen_strip_displays;
// The choice `Hide calls`: which calls have no row, and how the rows round them are set (`hide_calls`).
mod calls_hidden;
// The words of a spoken call that a line stands for have no row, and the rows round them are set as without them (`call_fold.rs`).
mod call_talk_slots;
// The fence `visual`: a page of HTML only where the switch is on, and what the card says of it that needs no window.
mod visual_html_fence;
// A plugin's scene is one entry more in the list of backgrounds, under its own key and drawn from data; a key is found late, and the slot holds the key (b2695).
mod thread_scene_entries;
// The painter of a plugin's scene without a window: the spring, where a layer lies, the colours that are read of a picture, and that the words stay legible over the lightest and the darkest scene (b2699).
mod scene_paint_plan;
// What each card can ask of the person, kind by kind: a row for every card, and a test that fails for a card that has none.
mod ask_kinds_by_card;
// What the row of the background calls each entry: a scene says its plugin only where two entries would read alike (b2966).
mod thread_backdrop_labels;
// Where a background stands: a picture or a scene stays behind a conversation under a stronger veil, the field of letters keeps the empty room, and a state or a sheet takes every one away (A1145).
mod thread_scene_stands;
// The card that chooses the background: the kind of look a picture is made for, the groups and rows of its tiles, where the arrows go, what a choice writes, what the Threads wear while it tries one (A1145).
mod scene_card_logic;
// A project's own scene: what a Thread wears in a project whose table says a background, in one that does not, and while the card tries one (A1145)
mod thread_scene_projects;
// A Thread's own scene: the one it chose for itself over its project's and the setting, a Thread that chose none following its project, and what the card tries over both.
mod thread_scene_thread;
// The faint ink as the thing of a row: quieter than the verb's in every scheme, in the ways a window wears one, and the numbers of Cursio's two looks (his A1038a).
mod thing_inks;
// Two calls that differ only in the words of what they are for are two rows (b3193).
mod call_purpose_rows;
// A table copied as cells, a tab between the cells and a line for each row (b3391).
mod table_cells;
// What the marks and the lists do to the words of the field, as pure edits of its text, and that the keys which run them are read for the system and are no key of the window's.
mod prompt_marks_edits;
// The commands over words that are hard on a text box and over code that must stay as written: taken back byte for byte, edits on the edges of characters, fences never touched.
mod prompt_marks_exact;
mod prompt_marks_links;
// The words of a draft read as what they say: what is not drawn, which offsets are one place, what a selection and the keys that take letters away make of them.
mod draft_styles_map;
mod draft_styles_random;
// What a draft keeps as it was typed (code, stars beside signs, a link not finished) and that all of it selected is the whole text.
mod draft_styles_source;
mod format_bar_tests;
// Which picture ends a turn: the last one that a call of a browser tool gave back, where the row of the call is behind a shut line.
mod page_picture;
// What is known of the port of the server that the chip over the field names: asked once while the question is out, held for a few seconds, and asked again when it is old (b2653).
mod port_watch;
// A line of what the program said that is a sentence is read in the window's own face and counted for `more` in that face (b2587).
mod error_card_sentence;
// Which pictures the gallery of a Thread lists: the ones it draws, newest first, each file once.
mod gallery_pictures;
// The address that is typed in the box of a link: a name of a site is given a scheme, a path or a name of a file is not (b3279).
mod prompt_link_address;
// The key that writes a line at the end of an item of a list: the next item, the next number, the lead of the line, and the end of the list at an empty item (b3280).
mod prompt_lists_continue;
// What Return, Tab and Shift and Tab do to the words of the field inside a block of code, as pure edits: the indentation is kept, lines go in and out by a step, fences are no code.
mod prompt_code_keys;
// The same edits, and the same drawing, for words with the `\r\n` breaks of a Windows paste as for words with `\n`: no edit ends between the two bytes of a break, and no break of the words is changed.
mod draft_windows_breaks;
// The way in for a quote that is written into the draft: behind `> `, held apart by blank lines, no byte of the words changed, the caret where the comment goes.
mod prompt_quote_in;
// What a chip inside the words of the field is, apart from the window: which offers are chips, the name and the words of each, the token that tells it again, its tip (b3282).
mod prompt_chips_model;
// The two ways of setting the calls that Cursor has beside `Grouped` and `Every call`, as data (b3269).
mod calls_density;
// The field that changes what was said already: a queued message taken back, or the goal written again, with its banner and the Cancel that puts it all back where it stood (b3285).
mod edit_session;
// The permission that Cursor Agent asks before it calls Cursio's own question tool is worded as the tool, in plain words (b2993).
mod own_question_tool_words;
// A stream that has told nothing for three minutes is a connection that stalled: only the word is given, with the Stop beside it (b3384).
mod live_line_stalled;
// A stall is offered ONE press, `Stop and send again`, where no call is open and nothing in the turn changed anything on the disk; where it is not, the line says why.
mod stall_offer;
// A Thread that was at work when the computer came back counts the agent's silence from the return, says so, and offers the person's press sooner, never over a call that is open.
mod return_stall;
// The tips of the quiet line under the field of the empty Thread: which have something to say, which stands as time goes by, how it fades, and the room that the line needs (b3395).
mod tips_facts;
// What the Thread remembers of the branches that its agent worked on, and the part more that the tip of the chain says of one that it has not (b3382).
mod branch_unworked;
// The folder that was made for a Thread with no project, as the chip over the field and its tip say it: two words, and when it was made (his A1131a).
mod scratch_folder_chip;
// The folder that Cursio made for one assistant alone, as the chip over the field and the chain say it: what it is, and not the name it has on the disk.
mod own_folder_chip;
// The words of a call of computer use: which calls are one, what its row and the line over the field say, the caption of its picture and the place of the pointer (b3377).
mod computer_row;
// The card of the windows that the agent looks at: which picture is of which window, what stands in front, how many windows and for how long (his A1105).
mod computer_card;
// Which titles of a call name the picture of a page: the call of the Puppeteer server that takes one is such a title, and a picture of the screen is not.
mod page_picture_names;
// Where a key that steps a list goes: after the one that is on, round to the first, over the places that are passed (b3576, b3589).
mod key_steps;
// The draft that Control-S puts aside: what the key does from what the field and the slot hold, and how a second draft joins the first.
mod draft_stash;
// Which message of the person the key that edits the nearest one opens, from the rows of the last frame (b3594).
mod nearest_message;
// The AltGr key of a PC keyboard types a character: the card of a question that waits gives it to the person's message and not to the keys that Control and Alt name.
mod altgr_ask_card;
// The digit key under AltGr types a character, and picks no row of the question that waits from the field.
mod altgr_digit_pick;
// The AltGr key of a PC keyboard types a letter, and the keyboard on the words begins a message with it.
mod altgr_letter;
// Where the host of a web address ends: at a backslash too, as a browser reads it, so that the question of a link of another computer is not asked past (link_ask).
mod link_ask_backslash;
// What VoiceOver and Narrator are told of the Thread: the kind and the name of each row, a long answer a block at a time, and the line of the work as a status whose name does not tick.
mod screen_reader;
mod wheel_idle;
// A block of code that is being said never gets shorter while its closing fence is typed: the beginning of the fence is held back, as the beginning of a table or of a call is (b4776).
mod stream_fence;
// A count of one is a singular, in English and in Russian: the lines that count tools, places and calls are counted nouns (b4845).
mod counted_nouns;
// The head of a phase of to-dos says its count once, and the blocked badge is for the status `Blocked` (b4846).
mod plan_card_words;
// The size of a file is said in the unit that it does not round up out of, and the words of a path with a quote in it read back whole (b4846).
mod sizes_and_paths;
// Two small marks of state that outlived what they were about: the late answer of the look at a version, and the marks of hunks in rows that a rewind cut (b4846).
mod small_state_mends;
// A word of the Thread that the code compares is compared as the window says it, not as the code spells it (b4851).
mod language_compares;
// A message that the person steers into a turn that goes on is a part of that turn (b5053): the tasks its end counts, the permission pairs and the room of the answer above its end.
mod steered_turn;
// A permission that the agent went on without leaves the row of the call that ran, and a refused one still takes the row of the call that did not.
mod overtaken_permission;
// A tool of an MCP server is said by its server and its tool on the row and on the card that asks, for every agent whose recorded run has one.
mod mcp_call_words;
// A helper that an agent's roster lists under the call that began it is one task in the line under the answer, not two.
mod finished_children_under_a_call;
// A subagent under a call that failed or was cut short is over with it, whatever its own row went on saying.
mod subagent_under_failed_call;
// The scenes that come with the app stand in the list of backdrops after the looks that are no scene.
mod shipped_scenes_list;
// The row of one call of Cursio's `pane_list` as five agents worded it, and as each card says it (b5380).
mod vendor_tool_rows;
// The row of one read of `notes.txt` as four agents worded it, and as each card says it (b5377).
mod vendor_read_rows;
// The time of a helper's row and panel: a row that says Working counts although its call ended, a launch call is timed to the last step of the helper, and a helper that is over keeps its time.
mod helper_clock;
// The rows of Hermes Agent's mode menu are found under the id of the option that is its mode, and none of them is the lock.
mod hermes_mode_kinds;
// The key that steps the mode passes over the mode that asks nothing, found in both lists of the card (the `Mode` setting's values and an option's).
mod key_steps_option_modes;
// The one line that says what started a Thread that an Automation's run made: a sentence for each trigger, none for a start by hand.
mod started_by_words;
// What the row of a helper that waits carries to answer it: Deny and Allow once, or a chip for each choice, and which helper a question is.
mod helper_answers;
// The words of a web page that a mention names, read from a text of ampersands that name nothing, and where an entity ends.
mod page_text_hostile;
// The cap on the marks that open a container at the front of a line, for the words that come to the library by a way other than the blocks of a Thread.
mod marks_tamed_hostile;
// A link whose destination is a path names the file, without its lines, and an address or an anchor names none.
mod link_to_file;
// A message goes with the indent of its first line of words, and without the blank space around it.
mod sent_indent;
// The turn that the card at its end is of: from the first message of the person after the footer before it, so that a message taken in and a turn of the agent's own are read as one turn each.
mod turn_by_footer;
// The shapes an answer is written in (bold, a link, a table with a bar in a cell, a heading with a hash, code under a list item, emoji, right to left), each asked of Copy and of Find.
mod answer_shapes;
// The copies of the items that the rows in sight are made from are kept while the rows of the log are as they were.
mod row_items;
// A prompt that another agent sent is said by the cards of the Thread without the mark in front of its words.
mod sender_words;
// The files that a Thread worked on last, which an `@` offers first: the latest first, each once, from the folder of the project, and only those that are there.
mod at_recent_files;
// A call of a kind that nothing of the Thread has a word for, given words, is the row of a tool of a server: the title, what it was given, what came of it.
mod unheard_kind_row;
// The backticks of a command that are its own (a substitution at either end) stay in what Copy command and Open in Terminal pane take; only the pair or the fence round it goes.
mod command_ticks;
// What a Thread asks of a folder to draw itself and to make its `@` list is asked away from the thread that draws (`stuck_disk`).
mod look_disk_stuck;
// The same for a folder that is slow and not silent: the files that the calls and the words of a Thread name are waited for one moment, and what the folder says after it is kept for the look that comes next.
mod links_slow_disk;
// What an answer puts on the clipboard: the words as the window shows them under the message, in its menu and at the end of the turn, and the Markdown it was written in as the second line of the menu.
mod copy_forms;
// A file that changed in its line ends alone: words at the end of its row, and no figures to give.
mod line_ends_only;
// A helper at work that said nothing for ten minutes is quiet, counted from the last look at which its card held more or other than before.
mod helper_quiet;
// An install of its own that has brought nothing for a minute says so on the card of a first Thread, after the line it had.
mod start_idle;
// What a Thread of a day makes again for each piece of the turn that goes on: the pills over the field and the summary that each frame reads are kept for the rows before the turn while nothing changed among them.
mod long_thread_summaries;
// An agent that reaches for its server again: the line and the pill say it in the words of the window, whatever row is at work, until the engine puts the words back (`chat::reconnect`).
mod live_line_reconnect;
// What of the list is painted where the pane is see-through: its own box less what is under the card that sticks and over the ground of the way back, decided once for the whole list.
mod list_cut;
// The card of the plan that Devin asks to approve, the line that the Thread keeps of the answer, and the mode that its chip says after it, read from the real recording that the engine replays.
mod devin_plan_card;
// What a reader hears for the header of a helper's card: its title, its kind and how the helper stands, in every state.
mod helper_header_name;
// What the card of a helper opens to in the Thread as one strip: its last calls and its answer, with how many calls came before and that the answer shows its last lines where it is cut.
mod helper_strip;
// A jump to the end of the Thread while the agent writes goes to the end where it is, as arithmetic: the list is put on it within half a line and not by all that was written meanwhile.
mod jump_chase;
// The open box of a command at work follows the end of what it prints while the reader is at the end, lets go when he scrolls up and keeps his place; it holds a hundred lines of which the shut row shows five.
mod live_box_follows;
// A call that waits for the person's yes says so on its row and its verb stands still; a question, a plan, an answered permission and a call that no ask holds up are not waited for.
mod waiting_row;
// What is told of the lines that the box of a command at work does not hold says how many they are, and a reader who scrolled up keeps the lines that he is at while the first go.
mod live_box_place;
// The row of a call of one agent to another through Cursio's own server says the deed (`Started` `a worker`) and not the names of a tool and a server, and a call that failed keeps the row of a tool of a server.
mod agent_deed_row;
// The model ids that a custom provider can have, through every place that holds one (ids down, places across): the row, the chip, the search, the pick read back, the lines of a screen and a helper.
mod custom_model_ids;
// A call of one agent to another is said by the Thread's row and live line, the rail, the Board, a tab, the card that asks, the banner and the queue from one table of words, for an agent in a Thread and for one in a Terminal.
mod deed_one_voice;
// The rows of a Thread that the person opened are kept for it in a file of its session, found again where the session tells the conversation again, and dropped with the Thread.
mod open_rows_kept;
// Where a Thread was read is kept for the next window in a file of its own (not a word of the conversation in it), for one Thread of one project, and let go of with the Thread.
mod reading_files_kept;
// Every door that gives a start up says the one word of its act, and `Stop` is left to what ends a turn, in both languages of the window.
mod start_door_word;
// The reason that a stalled turn is not offered the press to say its message again is told in a person's words and not in the engine's, in both languages of the window, and the screen reader says it as the line does.
mod stall_reason_words;
// The card of a failed turn says `Copied` on its copy buttons for the time that every button that copied does, and for the row that was copied alone.
mod copy_sign;
// The marker of a GitHub alert at the start of a quotation is made the bold word of its kind, and nowhere else.
mod alert_quotes;
// The mark of the words of an answer, which tells a cached build of them from one of other words, changes with a byte anywhere in them.
mod said_hash;
// The keys of the field and the view of the session (`vendors::session_actions`) say one thing for every card, and what the window counts as a conversation is what the view counts.
mod session_view;
// The record of what stands over the Thread coming and going (`pin-flips.jsonl`): the watch, the number it blames, and the bound of the file.
mod pin_record;
// The cut of an answer into folds and words keeps every word of it, asks little of the allocator however long the answer is, and shuts a fold at the tag that took its opener.
mod folds_streaming;
// What «Insert text» reads of a skill's file, and the files it refuses (`skill_text_reader.rs`).
mod skill_text_reader;

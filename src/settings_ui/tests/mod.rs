pub(super) use super::*;

mod agent_list;
mod checkpoint_words;
mod computers_calm;
// The forms of the settings are one kit (`form.rs`) and nothing draws a typed line another way.
mod one_kit;
mod key_labels;
mod one_place;
mod pages;
mod projects_line;
mod small_words;
mod terminal;
mod agents_calm;
mod restart_calm;
mod agents_more;
mod tools_calm;
mod tools_every_agent;
// What the page says of a list that was put on an agent before Windows gave the third level its five words, and of the third level in the list of a Thread.
mod tools_windows_older_lists;
mod account_row;
// What the line of an account says when the rotation passes it over, and that the order a person put the accounts in is the one the rotation takes.
mod account_order;
mod cursor_rows;
mod project_choice;
// The filters of the search, `@changed` and `@project`, as words, and the list of what projects say for themselves.
mod search_filters_words;
// The row that each setting of the general file is told on, which a line of `@changed` goes to.
mod key_rows_table;
// The row `Scene` of a plugin's card: which plugins have it (A1145).
mod plugin_scene_row;
// The words of the row that holds the scene behind the Threads, and of the plugin that gives scenes (A1145).
mod thread_background_words;
mod schedule_failure_reason;
mod scroll_rows;
// The words of the choices made from tables of English have a row in the Russian table (b4921).
mod choice_words;
mod dimmed_rows;
mod lit_row_aim;
mod bring_reach;
mod agents_told;
mod agents_health_said;
// What each press of a button of the Agents page is doing and what it came to, kept ten minutes (the owner's A741).
mod agents_press;
mod font_cells;
mod pane_room;
mod head_edge;
mod page_chips;
mod offline_reason;
mod side_room;
mod hint_room;
mod scrollbar;
mod selection_picks;
// `glass = true` where the desktop cannot show through a window: the chain of the three places that already handle it (`build132_rex_small_parity` t3, b679).
mod glass_unsupported;
// The small words of Rex that Cursio now says at the place of a control (`build134_rex_small_words`).
mod rex_words;
// What the form that adds a computer says when it refuses an address (`build134_rex_small_words`).
mod rex_computers_words;
// The chips of the form of an Automation: the agents that are here, in the order of the `+` menu (build140, t2).
mod schedule_agents;
// What a row of the Agents page says of whether Cursio has heard the agent: the words for how long ago, and which agent a heard pane is (build195, h4).
mod agents_heard;
// Set up where no symbolic link can be made, and a Set up that fails half-way (build202, x1).
mod first_run_links;
// A failed Set up takes back what it made and looks at what is there now before it does: a file that somebody wrote in since stays (b4624).
mod take_back_keeps_others;
// The words of the keyboard page and of the row of a new tab that name keys, as a Mac says them and as a PC does (build202, x4).
mod pc_key_words;
// A picture and a group for every page, General first, and the picture of each listed page is its own (`build242_settings_names_icons_general`).
mod page_icons;
// The Subscriptions page: what each agent says of its plan, and what the agents used (`build280_subscriptions_place`).
mod subscriptions;
// One sentence under the title of each page, the rhythm table of the head and the labels, and the search that reads the lead (`design51`, his A835).
mod page_leads;
// Which words a search takes for the Keyboard page and which it leaves to the settings that share them with a command.
mod keyboard_search;
// What a link left by an earlier Cursio window is to a Set up and to the row of the agent: made again when its library is gone, left when another Cursio has its copy there (his A979a).
#[cfg(unix)]
mod earlier_links;
// The row `Web links` without a window: what each choice writes into `[terminal]`, and what is left as it was.
mod web_links;
// The Diagnostics page: its place before About, its name, its picture and its lead, and how it inks what it says (b2609).
mod diagnostics;
// The page `macOS permissions` without a window: the standings, the buttons and the panes (b2608).
mod permissions;
// A leave for each of the microphone and the speech recognition, and the standings that a profile, a switch-off and a copy that cannot ask make.
mod permission_states;
// What stands behind a no to Screen Recording and what the page of the permissions and the row of the Tools page make of it: a leave that waits for a reopen is no refusal.
mod screen_behind;
// What the page of one agent may write of an agent's files: Codex's four keys by a press, and nothing else (his answer `d69_writes`).
mod agent_page_writes;
// Where the page of a throwaway home looks for the folder of each agent that has hooks: one list, made from the cards, so a card that is added needs no member of its own.
mod places_list;
// The state word `Is set up` and the port button `Forward port` have rows of their own, apart from the button `Set up` and the `Forward` of the browser and the menus.
mod two_words_two_rows;

// The Reset of a row without a window (b3476): what a pick weighs, the keys a row's button takes out, and what the file comes to.
mod reset_rows;

// The link to one setting without a window (b3477): the name of a row in it, and what is read as one.
mod row_link;
// The row of the extended palette and the palette: no door stands before the command that turns it on (b3499).
mod extended_palette_doors;
// The row that each switch is drawn on, and that exactly one door (its command) leads to each switch, whatever words its name and its row's title share.
mod switch_rows;
// The cut of the label of a page in the list of pages at the side of the window: whole words, whatever the room and the language.
mod rail_labels;
// The carousel of looks on the Appearance page: its cards, its pages and its glide (b3478).
mod theme_carousel;
// The block `Color schemes` of the Appearance page, without a window: which look each strip lights, what a card writes and what a heading says.
mod theme_modes;
// The caption under the row `Animation style` (b3447): which of the style and Reduce motion say that animation is disabled.
mod animation_caption;
// The card of the settings for a window of a given size and the room that the page of an agent has in it (his A1085j: the sheet was too small for the settings in it).
mod sheet_room;
// The line `Last checked`: a number of seconds in the file of the check that no clock reaches is no time, and the line is not said for it.
mod last_checked_reach;
// A setting that a block draws inside itself is found by a search as a row is (b5001).
mod within_items;
// The line under the row of an agent that starts only the tools of its own list says how Cursio's tools reach it, and no other agent has that line (b5379).
mod tools_door_note;
// When the Agents page looks again at what is installed: the end of a command, the shell that is asked again.
mod agents_look_again;
// The card `Server log` of About: what it keeps of the server's log, what it takes out of it and where it cuts a line.
mod server_log_card;
// The row `For plugin authors` of the Plugins page opens the page of the docs that names the places a plugin may fill.
mod plugin_authors_row;
// What a line of the catalogue offers at its right: a button for what can be done and, for a plugin that is here and up to date, a word of its state.
mod plugin_catalogue_offer;
// What the page says of a program that was found: `Found` until it has run, then `Installed`, `Ready` where Check passed, and why where it could not be run or did not answer.
mod agent_runs;
// What the list of agents asks of an agent that is not all set up: a step only where it is used in a Terminal tab and its hooks are not all in place, and the words and tips that go with it.
mod agent_list_stand;
// What the Tools page says once a change of an agent's tools has ended: the failure of the command, or what its list says when it is read again.
mod tools_verdict;
// What the row of an update says once a Reconnect now has an end: only for the press that stands, and never waiting after it.
mod reconnect_ends;
// The law of a press that acts: a table of the controls with where each asks, what it shows while it works and what it says when it did not work, read against the sources and the words.
mod press_law;
// One Russian text is the words of one English label: the texts of the pages of Settings, the titles of the palette's commands and the rows of keys read against the table of Russian words, and the names of the rows in a Russian window.
mod russian_one_word;

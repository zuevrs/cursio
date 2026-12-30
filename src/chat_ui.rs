//! The conversation with an agent that speaks ACP, shown as one: what the user
//! said and what the agent said, set as messages; what it did as cards that
//! open to show what came of it; what it asks as buttons. Not a screen of
//! text that a terminal draws, though that screen is there in the pane all
//! the same, and is one click away (the pane's header has both).
//!
//! What is shown is `chat::ChatLog`, which the terminal of the pane builds
//! from what `cursio acp` says of its conversation. What the user does here
//! (a message, an answer, a stop) is said back to it, and it does it as it
//! does what is typed.
//!
//! The pieces are the library's: the list of messages (`MessageScroller`,
//! which keeps to the end of it while that is where the reader is, and has a
//! scrollbar and a way back to the end), the message and its bubble, the
//! Markdown (`TextView`), the buttons, the field to write in (`Textarea`).

use crate::acp::{Detail, Step, StepStatus};
use crate::actions::{FindNext, FindPrevious, OfferAccept, OfferClose, OfferDown, OfferUp, OpenFind};
use crate::activity;
use crate::assets;
use crate::chat::{self, Ask, AskKind, How, Item, Tool, ToolState};
use crate::chat_msgs::{self, Action};
use crate::chat_offer::{self, Kind as OfferKind, Offer};
use crate::chat_options;
use crate::chat_states::{self, States, Way};
use crate::chat_tools;
use crate::escapes::Inked;
use crate::design::{self, Surface as _, Tone};
use crate::field::{Field, FieldEvent};
use crate::highlight;
use crate::probe::{forget_named, named};
use crate::terminal::Terminal;
use crate::theme::{Theme, mix};
use crate::design::{Form, Shaped};
// The looks are named only by the tests of this module and of its children (the code asks the theme, not the look).
#[cfg(test)]
use crate::theme::Appearance;
use crate::widgets::{self, round_button};
use crate::workspace::glyph;
use gpui_kit::component::attachment::{Attachment, AttachmentContent, AttachmentDescription, AttachmentMedia, AttachmentTitle};
use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants as _};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::input::{
    Backspace, DeleteToBeginningOfLine, DeleteToPreviousWordStart, Enter, Escape, InputEvent, MoveDown, MoveUp, Paste, Position, Redo, Textarea, TextareaState, Undo,
};
use crate::controls::DropdownFramed as _;
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::text::{TextView, TextViewStyle};
use gpui_kit::component::{Icon, Sizable as _, Size};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    Anchor, AnyElement, App, AppContext as _, ClickEvent, ClipboardEntry, ClipboardItem, Context, Div, Entity, EntityInputHandler as _, EventEmitter, ExternalPaths, FocusHandle, FontWeight,
    InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement, PathPromptOptions, Render, SharedString, StatefulInteractiveElement, Styled,
    HighlightStyle, StyleRefinement, StyledText, Subscription, WeakEntity, Window, div, relative, rems,
};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub(crate) mod ask_card;
// What a permission with no words of the agent's own asks: the banner of a permission drops the same question (`workspace/notify_actions.rs`).
pub(crate) use ask_card::UNNAMED_CALL;
mod ask_dock;
pub(crate) use ask_dock::{BoardAnswer, RailOffers};
// What the bar under the field has at rest and where the rest of it is (`build16_form_calm`): the rule as data, and its rows in the menu of the model.
mod calm;
mod calm_rows;
// The rows of the mode menus as rows of the kit of cards: a picture of each mode's kind before its name (`design39`).
mod mode_rows;
// How freely the agent acts, as the chip of the bar that is always there for an agent with a mode, and its menu of three levels and the switch of the plan.
mod access;
// The chip in the foot of the card that says where the Thread works, `folder > branch`, and what the pull request of the branch is doing: the window gives the Thread a
// source for each (`set_where_source`, `set_branch_source`).
mod branch_chip;
pub use branch_chip::{BranchChip, BranchTone, WhereNow, branch_dot};
// What the Thread's session can do from a message (`Fork from here`, `Go back to here`), as the window says it: what the strip offers and explains, and the refusal of the arrow before anything is changed.
mod branch_ways;
// The line over the field that says the folder is on another branch than the Thread.
mod branch_notice;
pub use branch_notice::{CheckoutAnswer, CheckoutWay};
// Whether the prompt cache of a Claude Thread is probably warm: the words of the context ring's tooltip and the line over the field that says it has expired.
mod cache_hint;
// What a Thread keeps between frames for the foot of its card (the plan's way back, its branch, when its agent last answered).
mod composer_row;
mod context;
mod cursor;
// What stands over the rows at the top of the list, put by the rows of the frame that draws it: the card of the message that is answered, the drawer of to-dos, the card of the windows.
mod stand;
mod edit_box;
mod element_chip;
// What the browser picked on a page with its Annotate button, as numbered chips of the field (`ChatView::add_annotation`) and as one block of data for the agent.
mod annotation_chip;
// What a Thread says to files let go on its tab while another tab is in front: whether its message takes them, and what became of them.
mod dropped_files;
pub(crate) use dropped_files::Taken;
// What the browser tells of an element that was picked on a page (`ChatView::add_element`): the window hands it to the Thread.
pub(crate) use element_chip::{ElementShot, PickedElement};
mod family_bar;
mod field;
// The field of a Thread that held a very long message and was emptied: the window gives the freed pages back a little after (`memory_notice.rs`).
pub(crate) mod field_freed;
mod field_row;
mod find;
mod find_lights;
mod glide;
mod govern;
mod handoff_bar;
pub(crate) mod handoff_preview;
// Which ask for that card an answer belongs to, so that the answer of an older ask that comes back last shows nothing (`handoff_request.rs`).
pub(crate) mod handoff_request;
// A run of the Thread's messages that is picked from their menus and copied as Markdown, after a card that shows it (`range_copy.rs`).
mod range_copy;
// `Make an automation…` in the menu of the person's own message (`automate.rs`).
mod automate;
mod heads;
pub(crate) mod held;
mod mermaid;
// The list of agents that a Thread is switched with: one list, three ways in (the row `Agent` of the model's menu, the name in the pane's head, the
// row over the field of an empty Thread), `build77_thread_first`.
pub(crate) mod agent_list;
// The first message of a Thread that went on with another agent in its own pane, as a small folded card instead of a box of words.
pub(crate) mod carried;
// The quiet strip of a Thread opened again from an omp that died in the middle of a turn: `Continue where it stopped` sends the plain words
// `Continue where you stopped.` (`build156_when_things_go_away`, D5; not omp's `/retry`, which a real omp answered with `Nothing to retry.`, 2026-11-05).
pub(crate) mod continue_where;
// Which company made the model of a row, for the mark beside its name in the list of models (`build77_thread_first`).
pub(crate) mod model_marks;
// The first menu's row of tabs, one for each agent that is ready, and the plan of what the lit tab lists (`design50b_model_menu_agent_tabs`).
pub(crate) mod agent_tabs;
mod model_menu;
pub(crate) mod model_search;
mod model_stars;
// The models that the person left out of an agent's list of models (`[model_hidden]`).
mod model_hidden;
mod motion;
mod nested_scroll;
// The numbers beside the rows of a change that came with an exact patch (b2200).
mod gutter;
// The words of a message of his that is open, as a box that scrolls its own lines past 300 points (b3259).
mod open_box;
mod newroom;
// The new tab's page: a page of tiles, one for each agent that is here and `Terminal`, the Thread's own lit and ringed, which a tab shows until the person
// chooses what runs in it (`design32_new_tab_start_page`; it took the place of the grid that `design29_new_tab_start_screen` drew in the room of an empty Thread).
pub(crate) mod start_page;
mod notes;
// How freely omp acts, as the chip of the access (its `tools.approvalMode`, which omp does not tell a window as an option of the session).
mod omp_approval;
mod omp_settings;
// The sheet of omp's settings over the screen of omp that a pane shows (`workspace::omp_door`), held by the pane.
pub(crate) use omp_settings::Door as OmpDoor;
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use omp_settings::stand_in_for_omp;
// The windows that omp opens on its own screen (its sessions to go back to, its models), drawn over the Thread as ONE sheet (`build66_omp_overlays`).
mod omp_sheets;
// Whether the way back to the latest is offered, and the message that was sent and has not come into the conversation yet: the whole of what the end of the list keeps between frames.
mod latest;
// The message that the reader sent stands at the top of the Thread, with the room that the answer grows into under it (the page of `scroller::page`).
mod send_top;
// What a real window does with the way back to the latest, one line each time its raw word flips (`pill-flips.jsonl`): for the blink over the field while an agent works.
mod pill_flips;
// What a real window does with what stands over the Thread, one line each time the card at the top, the chip over the field or the end card of an answer comes back within four frames (`pin-flips.jsonl`).
mod pin_flips;
// The detector of a flash for scripts and tests (`flashes.jsonl`): every frame written down as a table of places, and one pure function that says what vanished, moved,
// blinked or reflowed between frames (`pack_thread_no_flicker_measured_1203`). A build for people has none of it.
#[cfg(feature = "offscreen")]
pub(crate) mod flash_frames;
// The parts that a keeping which was cut off left in the folders of the kept files: taken away at the first keeping into one of them.
mod part_sweep;
// A long text that is pasted into the field is one chip over it (`build15_paste_chip`), and not a page of words in it.
mod paste_chip;
// A picture that was copied as a file, or named by words, goes along with the message as a dropped one does, and is not pasted as its path (`fix205_thread_paste_picture`).
mod paste_files;
// A picture that was copied as a TIFF or a BMP is kept as a PNG, which an agent can be shown and the Thread draws.
mod picture_png;
// A file that is dropped or copied is a picture by what is in it as well as by its ending, and one that no agent takes (a TIFF, a BMP, a HEIC) is made one that it does.
mod picture_files;
mod pictures;
// Whether the server that the chip over the field names is still there: a connection to its port that a task makes (b2653).
mod port_watch;
mod rest;
mod rich;
// The record of a page that jumped (`scroll-jumps.jsonl` in the window's home): a line for each frame in which the rows in sight moved by more than the hand gave them.
mod scroll_jumps;
// The log of a hand (`CURSIO_SCROLL_LOG`): a line for each wheel event over the list and for each frame in which the list, the room or the pill changed.
mod scroll_log;
// The list of the Thread: the library's scroller with the range of its wheel mask taken with the list's padding in it (`fix162_thread_scroll_jumps`).
mod scroller;
use scroller::{MessageScroller, MessageScrollerState};
// What VoiceOver and Narrator say of the Thread: a name and a role for each row, and the line of the work as a status.
pub(crate) mod screen_reader;
mod selection;
mod read_aloud;
pub(crate) use selection::{BAR_CONTEXT, QuoteSelection};
mod slash;
mod slots;
// The record of the frames that were slow while a Thread scrolled (`slow-frames.jsonl` in the window's home); a Thread says where its frame begins (`ChatView::draw`).
mod slow_frames;
mod strip;
mod stops;
// The tools rows of the `+` list: a row for each server, said once, what a new Thread would be given, and the way to the page where the level is set.
mod tools_list;
pub(crate) use stops::WINDOW_ESCAPE;
// A press anywhere on the Thread's own area makes its pane the one that has the keyboard, as a press on a Terminal pane does.
mod press_focus;
mod turn;
mod undo;
mod unread;
mod user_box;
// The messages that a plugin draws: which are offered to it, what it answered, and the tree drawn (`plugin_message`).
pub(crate) mod message_book;
mod message_tree;
pub(crate) mod visual;
mod rows;
mod row_items;
use rows::*;
mod cards;
mod start_card;
use cards::*;
// The age from which an agent's start says its seconds: the page of a session that opens counts from the same second as the line of a new Thread's start.
pub(crate) use cards::count_from_for;
// The pictures that go along with a message: small square thumbnails, and which attachment is which.
mod media_row;
// The files that go along with a message: ONE row of them, the chip that counts what the row has no room for, and the complete list.
mod attach_row;
// The picture that an answer names, looked at where the pointer rests on its chip or the keyboard comes to it, without opening it.
mod peek;
mod picture_watch;
// Pictures that stand in the words of the field, beside the text they belong to (`inline_media.rs` is the plain part).
mod placing;
mod comment_on;
// The words in angle brackets that are not tags (`Vec<String>`, `<your-key>`), set so that the library shows them as they were written.
mod angles;
// A reader a few points from the end of the Thread who opens or shuts a row stays at its end.
mod near_end;
mod code_blocks;
pub(crate) use code_blocks::{in_pieces, marks_tamed, prose_style};
use code_blocks::*;
// Words that the Markdown library panics on are set as the lines they were written in, and never given to it.
pub(crate) mod library_safe;
// The rows of a table that have no pipe at the start, given one, before the library reads them (the preview and TSP read it too).
mod table_rows;
pub(crate) use table_rows::with_leading_pipes;
mod list_slots;
use list_slots::*;
mod render;
use render::*;
// A Thread whose drawing broke: the card that stands in its place, with Reload and Open in Terminal (`build156_when_things_go_away`, D4).
mod undrawable;
// A Thread kept as its last picture under the card of a switch to the agent's own screen (`workspace::switch_picture`, build226).
mod still;
// The beat of a second that counts the seconds of a turn, of a program left running and of a port that is old: it runs only while one of them is there.
mod time_keeping;
mod in_front;
mod view_draft;
pub(crate) mod draft_owner;
// A draft put aside in one slot with Control-S in any Thread, and brought back once the next message is sent.
mod draft_front;
mod draft_stash;
// The messages that waited, put in front of the saved draft of the Thread that takes their place, with every place in it moved on (`carry_waiting_messages`).
mod draft_waiting;
// A file that a draft names and that is not there when it comes back stays in the field as a card that says so, and the message does not go without it (`draft_missing.rs`).
mod draft_missing;
// Control-G in the field: the words go to the person's own editor and come back (`draft_editor.rs`, `workspace/draft_edit.rs`).
mod view_editor;
mod view_edit;
mod view_find;
mod view_hit;
mod view_offers;
mod view_cite;
mod view_excerpt;
mod view_passages;
// «Insert text» on a skill of the `/` list: its instructions go into the field as words that can be changed.
mod skill_text;
mod recent_files;
mod shared_index;
// The files of the folders that the agent has besides its own, for an `@` (`more_files.rs`).
mod more_files;
mod view_hunks;
// `Stop and send again` on a stalled stream (`live_line::stall_for`): the press, and the same message said once more when the stop is over.
mod view_stall;
mod view_strips;
mod foot_row;
mod foot_chips;
// Which of the things that ask the person something stands over the field: one, in an order (his A1146).
mod over_order;
mod running_card;
// How long a program has been there and the second it is, said one way by every list of what runs: the tray of the chip and the card of a pane.
pub(crate) use running_card::{how_long, now_secs};
mod tray;
mod tray_view;
// What putting a Thread away does to the background commands that its agent left going.
mod archive_stop;
mod view_swap;
// What the arrow up of a new Thread brings back from the project's earlier sessions: read from the agent's own files (`sessions::earlier_prompts`).
mod recall_earlier;
// The lines that a card of a command leaves out between its first lines and its last: read from their file when the person presses the way to them.
mod filed_middle;
mod view_thoughts;
mod view_calls;
mod view_links;
mod view_pointer;
// The switch `Draw visuals in replies`, as a Thread that is open takes it up.
mod view_visuals;
mod history_rail;
// The person's messages of a Thread as an index of items and rows, which the keys between them and the line that names the message being answered read.
mod prompt_index;
// The keys between them (`⌘↑` and `⌘↓`), where they go and how the list gets there.
mod prompt_walk;
// The keys that page it (`PageUp`, `PageDown`, `Home`, `End`), as gliding moves of the list.
mod page_keys;
pub(crate) use prompt_walk::Toward;
pub(crate) mod reading_place;
// Where a Thread was read, in a file for the next window: the place that `reading_place` keeps in memory does not outlast a restart.
pub(crate) mod reading_file;
// The rows that the person opened in a Thread, kept in a file of its session so that the Thread opened again after a restart has them open as he left it (his study of eleven apps).
pub(crate) mod open_rows;
// These tests run in GPUI's test context, which the kit has only with its test support: the offscreen shape.
#[cfg(all(test, feature = "offscreen"))]
mod window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod queue_tests;
#[cfg(all(test, feature = "offscreen"))]
mod hit_tests;
// The field of letters and digits behind the room of an empty Thread, in the quietest ink, with soft patches that light and travel while the person is
// at the window (`design30_thread_glyph_field`): its life as arithmetic, the layer that paints it and what moves it. The key is `thread_background`.
mod glyph_field;
pub use glyph_field::set_background as set_thread_background;
// The list that holds the backgrounds of the window (the field of glyphs and Plain) and the scenes of the plugins: the row `Thread background` of Settings and the card of scenes are made from it.
// A scene is drawn from data and lives by the field's clock.
pub(crate) mod backdrops;
// What the file says of the projects' own scenes, told to the Threads with the setting (A1145).
pub use backdrops::set_projects as set_thread_projects;
// The painter of a scene that a plugin gives, one for every scene: its layers with their depth, the spring that the pointer pulls them on, and the veil that keeps the words of the room legible (b2699).
mod scene_paint;
// The scenes that a program of the app draws by the pixel on the graphics card over their still picture: the runner, the table of a program's passes, its clock and the hand's contacts. It is for the Mac;
// on any other system the still picture shows.
#[cfg(target_os = "macos")]
pub(crate) mod shader_scenes;
// The card that chooses what stands behind the Threads (`Scene...` of the palette and the row `Thread background` of Settings): every background as a live thumbnail, tried behind the card (A1145).
pub(crate) mod scene_card;
// The block under the rows of the model's menu, in the same panel: a track of the agent's levels whose top stop plays a show of the agent's own look
// (`design16_effort_slider`; it stood in a card beside the menu's lit `Effort` row until `build43_effort_in_menu`).
mod effort_card;
// A letter typed while the keyboard is on the words of a Thread goes to the field (`build35_letter_on_words`).
mod letter_on_words;
// The subscription under the field, one quiet line that a press opens as a card (`build280_subscriptions_place`).
mod limits_strip;
// The line that a plugin puts under the field, as data (`composer.line`, b2607).
mod plugin_line;
pub use plugin_line::PluginLine;
mod viewer_lines;
pub use viewer_lines::{ViewerLine, ViewerSource};
// The lines that plugins add to the menus of selected words, of a message and of the draft, and the card that shows what they made before anything is done with it (`plugin_action`).
mod plugin_acts;
pub use plugin_acts::{ActAsk, ActLine, ActWhat};
// The one quiet line after the last row of a Thread at work, which says what the agent does now (`design18_thread_alive`).
mod live_line;
pub(crate) use live_line::line_stands;
// The row under the last row of a Thread whose turn a plugin that checks turns holds: why, and for an ask `Done anyway` and `Tell the agent` (b1508).
mod turn_hold;
mod returned;
mod work_block;
mod work_join;
// How the answer that is being written comes into view: by whole words, at a pace that follows the stream and never leaps (`design20_thread_reveal`).
mod reveal;
mod ask_files;
// The earlier Threads of the project that `@` offers, and the bounded block of one that goes along with a message (`build58_at_past_thread`).
mod thread_refs;
/// Where a passage that was quoted from an earlier Thread stands in it (`thread_refs::passages::Anchor`): what the window carries from the chip of a quote to the Thread.
pub use thread_refs::passages::Anchor as PassageAnchor;
/// What a test of the window needs to name a passage of a Thread by (the tests of the chip of a quote that was sent).
#[cfg(test)]
pub(crate) use thread_refs::passages as quoted_passages;
// A question asked beside a Thread, in a fork of its session that only reads (`build48_side_thread`).
pub(crate) mod side;
// A side question of omp's own (`/btw`, b2395): omp answers it from the session as it stands, and its card is over the pane as the card of a side is.
pub(crate) mod btw_panel;
// A review of a turn by another agent, asked with one button under the turn.
pub(crate) mod reviewer;
// The summary that carries a Thread on into a new session when a session cannot be gone back to or the account has to change
// (`build55_carry_on_summary`): made from the rows with no model, and put in the field of the new session, not sent.
pub(crate) mod carry_summary;
// The line over the field that offers the one step of git and GitHub that the folder of the Thread waits for (`g1`, `build95_git_where_the_thread_is`): the
// window gives the Thread a source for it (`set_git_source`) and a press goes back as `ChatEvent::GitBar`.
mod git_bar;
pub use git_bar::{GitAsk, GitFacts, GitStep, GitView, PullRequest, plan as git_plan};
// The chip of a link to an issue or a pull request of the project's own GitHub remote (`g5`, `build95_git_where_the_thread_is`): the window reads what
// GitHub says of the links that a Thread holds (`ChatEvent::IssueRefs`), and what it said is kept for the Markdown of the answers (`issue_chip::extensions`).
pub(crate) mod issue_chip;
// The plain words `owner/repo#12` of a message, written as the link a chip is made from once GitHub has answered for them (`plain_refs`).
mod plain_refs;
// Where a paragraph that is longer than a row is cut into rows, so that the words, a span of code or a link and a cluster of letters stay whole
// (`b476`).
mod piece_cut;
// When a message came, as this window saw it come, and the quiet time over its top edge while the pointer rests on it (`t1`, `t7` of
// `build98_g2_threads_small_hands`).
mod when;
// The small menu of a link or a picture of the Thread (right button) and the sheet that shows a picture as large as it goes (`t2`, `t3`, `t4`).
mod small_menu;
mod link_menu;
mod picture_menu;
pub use picture_menu::ThreadPicture;
mod picture_viewer;
pub use picture_viewer::{Cropped, Marked, PictureViewer};
// A diagram of a reply as a picture of its own: `Expand` opens it in the viewer, and the menu of its message copies it as an image (b3398).
mod diagram_image;
// The two keys that step what an agent has a list of from the field: Shift-Tab the mode, Shift-Command-/ how much the model thinks (b3576, b3589).
mod key_steps;
// The sheet that lists the pictures of a Thread side by side; a press on a tile asks the window for the viewer.
mod gallery;
pub use gallery::{GalleryEvent, PictureGallery};
// A single line break inside an answer is a line break, and not a space as Markdown reads it (`t1`, `build97_p3_threads_browser_computers`; his Q9 A).
mod soft_breaks;
// The card that opens over the row of a child agent when the pointer rests on it: what the child was sent to do, whole (`t2`, `build97_p3_threads_browser_computers`).
mod assign_card;
// The card that opens over the shut row of a search, a fetch or a search of the web when the pointer rests on it: what the call found, as a short list (b3270).
mod results_card;
// The menu of a call's row, where the right button is let go on it: `Open in Terminal pane` and `Copy command` of a command (b3271), `Copy output` and `Hide input` of a call of a tool of a server (b3272).
mod row_menu;
// What Return and Command and Return do while the agent works (queue, or steer into the turn), and what the send button's tip says of them (`t1`, `build138_thread_send_models`).
mod send_ways;
// What the session of this Thread can do (`vendors::session_actions`), for the paths that act once and ask at the moment they do: a spoken turn handed over, an assistant.
mod session_actions;
// The way back to a message that the line lost after the field had let go of it: the Up arrow in an empty field (`send_recovery`).
mod send_recovery;
mod unsent;
// A message set to go to this Thread at a moment the person chose: its book, its file, the moment's look and the cards over the field (`send_later.rs`, `later_kept.rs`).
mod later_send;
// The name of a model in a row of its list, cut to the row's width at a whole cluster of letters (`fix204` t6, b920).
mod model_name;
// How narrow the Thread's pane is, said once (`class`): the parts of the Thread that change for a narrow pane ask it (`build158_thread_narrow_rules`).
mod give_up;
mod narrow;
// A door of a wait in a box that wraps is left out whole where the wrap sends it to the line that the box has no height for (not drawn, not under a click, no key).
mod door;
// A call that a model printed as words and did not make (`<｜DSML｜function_calls> ...`), read as what it is: a quiet block that opens to the text, and
// never paragraphs of angle brackets.
mod printed_call;
// `<details>` in an answer is a fold: it is cut out of the lines before the library reads them.
mod folds;
// A formula in an answer, `$x$` and `$$ ... $$`, is set as code and no longer printed as the source it was written in.
mod math;
// ... and where the formula is understood it is typeset: the names of TeX, the tree that it is read into, the boxes it is laid out as, and the drawing.
mod math_symbols;
mod math_tex;
mod math_layout;
mod math_draw;
// A line of code that goes on past the edge of its block, and the soft edge that says so.
mod code_fade;
// A drag inside a block of code selects its lines.
mod code_pick;
// A command's output in the colours that it printed.
mod ink;
// Where the work of a new Thread runs, `This folder` or `New worktree`: the chip in the row over the field of the empty Thread, its menu and the line under the
// field while the worktree is made (`design27_new_task_as_a_chip`). The window says what it says (`set_isolation_source`) and a press goes back as `ChatEvent::Isolation`.
mod isolation;
pub use isolation::{Choice as IsolationChoice, Isolation, Making as IsolationMaking, OnBranch as IsolationBranch, MAKING as ISOLATION_MAKING, STOPPING_GIT, STOPPING_SETUP};
// The card that hangs under the field while the making of a Worktree is held at a step that did not end well: the step, the end of what it said and the ways on.
mod isolation_halt;
pub use isolation_halt::Halt as IsolationHalt;
// Whether the keyboard is in a field that the Thread draws besides its line to write in, which the window asks to note the pane it is in (`Workspace::sync_focus`).
mod keyboard_in;
// The door from a plan to the work: `Copy plan` and `Implement in a new Thread` under a plan that was decided, and the words of the plan that they carry.
mod plan_door;
// The Run button in the head of a block of shell: which blocks have one and the lines that a press types into a new Terminal tab.
mod run_block;
// The well of a command's output: how tall a line of it is, a whole number of lines tall at rest, and what it says of the lines under its edge.
mod well;
// An answer that is being written and stops inside a mark (`**the`, a lone backtick, half an address) is shown with the open marks closed.
mod mend_stream;
// The one card of the Thread: the frame, the head, the rows and the foot that the card of the files a turn changed, the queue of messages that wait and the plan are drawn
// from (`build315_thread_cards_one_style`), and the key cap that the rows of a question have their letter in.
mod thread_card;
// The one card between the last row and the field, the family of the field's own (`thread_card::Seat::Field`): the switch of agent, the budget, the restart, the offer to compact, a lost answer,
// the branch, the plan's limit, the line of the cache, the programs left running, the banner of an edit and the strip of the dictation are drawn from it.
mod foot_card;
// What a window and the shell say to it: that a sheet is over the Thread, so that the cards stand under it.
pub(crate) use foot_card::{SheetOf, sheet_over_cards};
// What the agent says that the person writes next (AIR `promptSuggestions`): grey in the empty field, with a `Tab` that takes it.
mod suggest;
// The capsule of a question that the agent asks and does not wait for (`Event::Later`): `? 2 questions` at the end of the working line, which opens the card.
mod later_ask;
// Where a sign-in goes when the page that the agent opens ends in a code: the line under `Sign in` of an agent that signs in at the terminal of the pane, and the pill on the
// field's edge that offers that terminal while an agent signs itself in.
mod sign_in_way;
// The card of a subagent that an agent runs by itself, one for each from the first: a mark, the title, one line of what it does now, the subagents it started under it, and what it opens to.
mod subagent_card;
mod subagent_list;
// The question of a helper that waits, said on its row of the list with what answers it (`Deny` and `Allow once`, or a chip for each choice), so that it is answered where it is found.
mod helper_answers;
mod subagent_view;
// What a helper's own Thread says: whose helper it is and the brief that it was sent, and where each answer went.
mod helper_intro;
// The comments that were put on lines of a change as ONE chip in the field and in the message that was sent: `Review` over `3 comments · 2 files` (`b2077`).
mod review_chip;
// The card of what a turn did in git, under the card of the files it changed: the hash, the subject, the pull request, and what its checks said (`b2072`, `b2073`).
mod git_turn_card;
pub use git_turn_card::GitAct;
// The card of the commands of a Thread that `/help` puts at the end of it (b2401): the window's own and the agent's, cut where the agent's are many.
mod help_card;
// What the Thread says when the ground under it moves (a compaction, a model that changed, an agent that left programs running, a cold cache, a limit waited out):
// the small things those rows share.
mod context_switch;
// A change of the model or of the effort that the agent made by itself, said once in the Thread (b2076): what is watched; its row is `notes/model_line.rs`.
mod model_change;
// The card that says what a switch of agent ends, where the old agent left programs running (b2080): asked by the window before the switch, answered by two buttons.
mod leaving;
// The offer to compact a quiet Thread that holds a lot (b2837): one card over the field, `Compact` and `Not now`, once for each quiet.
mod compact_offer;
// The budget of a Task (b1721): the agent is stopped when the Task has cost what it may, and one card over the field says so with `Add`.
mod budget_guard;
// The result of a tool of a server that is one JSON object or list, as lines that open and shut (b1695): the lines are `json_fold`'s.
mod json_tree;
// What the right-click menu of the field offers for the word at the cursor that the system's dictionary calls wrong (b1695, b2581: the dictionary is `crate::spelling`'s).
mod spelling;
// `Resume at 18:40` on the limit line and what the line shows while it waits (b2064); the window's side is `workspace/limit_go_on/hand.rs`.
mod resume_at;
pub use resume_at::{ResumeOffer, ResumeState, Said};
// What started a Thread that an Automation's run made, said in one muted line at the head of the strip under the field (`strip::started_by_words`); the window knows the run.
mod started_by;
// An assistant named with `@` in the field: what would be handed over to it, told to the window, which shows it before anything is (`@name`, rows 6 and 7 of the assistants).
mod hand_over;
mod at_assistants;
pub use hand_over::Handing;
// Whom a Thread is with, where it is an assistant's: its name and Project over the Thread and in the words of the empty field.
mod addressee;
pub use addressee::Addressee;
// The page of an assistant, in the place of the list of its Thread until the person goes on into the conversation: its head, four tabs and what the records say (`assistant_space.rs`).
#[path = "workspace/assistant_command.rs"]
pub(crate) mod assistant_command;
mod assistant_space;
pub(crate) use assistant_space::rules_panel::RulePresentation;
pub(crate) mod assistant_room;
pub(crate) mod merge_proof_card;
mod screen_overlay;
pub(crate) use assistant_space::skills::Selection as SkillSelection;
pub(crate) use assistant_space::{Transfer, transfer_excerpt};
pub use assistant_space::{Act as SpaceAct, Given as SpaceGiven};
// What an assistant's agent is told of who it is and of what its person decided for it, once, in front of the person's first message in the Thread.
mod standing;
mod standing_latch;
pub use standing_latch::StandingNote;
// The work that the assistant of a Thread would hand to another agent, shown over the field before anything is started, and the yes that may become a standing rule (rows 1 to 3 of the assistants' handoffs).
mod delegate;
pub use delegate::{Act as DelegateAct, Delegation, Keep as DelegateKeep, Kind as DelegateKind, Note as DelegateNote, Offer as DelegateOffer, Piece as DelegatePiece, Rule as DelegateRule, Stand as DelegateStand};
// What a task that a helper did changed and which checks were seen to end, under the row of its result: the window looks, the Thread draws the line, and what a press on it asks is `ChatEvent::Evidence`.
mod evidence;
pub use evidence::{Act as EvidenceAct, Evidenced, Evidences};
// The commands that only the window has, where an agent's screen has them too (`/copy`, b2398): what the `/` menu lists of them and which of the words typed is one; what each does is `slash.rs`.
mod slash_doors;
// A long command that is at work is followed: its card shows the line that is being written, with the loops and conditions it stands in pinned over it.
mod command_follow;
// The window that a key took the picture of, as the field of a Thread takes it: ONE chip beside the picture, called by the app and the title (b2604).
mod window_chip;
// `Attach <app>` and `Choose another window` of the `+`: the capture of a window by hand, for the Thread whose field it is (b2604). A PC has no such capture.
#[cfg(not(all(windows, not(test))))]
mod attach_window;
pub(crate) mod card_reply;
// A message typed in a Thread whose agent ended resumes the Thread and goes with it, from the field that stands under the band (b2415).
mod resume_by_message;
// `Move to background` on the row of a command that is at work, where the agent's steer moves it (b1699).
mod command_background;
// How wide the column of a Thread is and whether the long lines of code wrap, as the rows of the settings say (`thread_width`, `wrap_code`).
mod column;
// How big the agent's words are in a Thread, apart from the window (`thread_text`): the step the settings chose, and the Thread that is told it.
mod text_size;
use column::{column_cap, column_guess, wrap_lines};
// The card of the windows that the agent looks at while it works with a computer: the pictures its own calls bring, one frame for each window (his A1105).
mod computer_card;
// Which calls have no row of their own, as the choice `Hide calls` of the settings says (`hide_calls`).
mod hidden_calls;
use hidden_calls::{HideCalls, hides_call, hides_thoughts};
// The limit that is known before the first message (b2853): a new Thread of an agent whose plan is full says so in one quiet line, with the button of the agent that is ready.
mod limit_ahead;
// The one value that the window sets and every thread reads, behind a lock: the registry of the scenes and the setting of the Thread's background keep it, in the program and in a test (b3012).
mod process_slot;
// The marks and the lists of the words in the field (`**bold**`, `- `, `1. `, a fence for code) and the links as pure edits of the text; the commands that put them on the
// field, the keys that run them, and the bar of ten buttons that stands over the selected words (`format_bar` names the buttons, `view_format` draws the bar).
mod prompt_marks;
// What the words of a draft say when they are read as marks: the characters that are not drawn, the places of the screen they leave as one, the selection and the keys that take
// letters away over them. It is pure: the draft's words are the one text, and this is only how they are read.
mod draft_styles;
// The draft drawn as what it says, and the keys that go by what is seen over it (`draft_styles` is the reading; this is the window's side of it, behind the feature `kit-styles`).
mod view_styled;
mod format_bar;
mod view_format;
// The keys of the field inside a block of code: Return keeps the indentation, Tab puts lines in and out, and Command and Return is the key that sends (`prompt_code` is what they do
// to the words, `view_code` the window's side).
mod prompt_code;
mod view_code;
// The picture of a page that the agent took, shown again under the answer where the call that took it is behind a shut line (`page_picture`).
mod page_picture;
// The chips inside the words of the field: a mention that was chosen from the list of an `@` stands in the words as one piece that the field draws as a chip
// (`prompt_chips` is what a chip is, `view_chips` draws it, writes it and takes it out).
mod prompt_chips;
mod view_chips;
// What the card of a sent message shows of the Thread around it: dimmed while another message is edited or going back is asked (b3261).
mod user_state;
// A table of an answer opened as large as the Thread lets it, in a sheet over the Thread (b3264).
mod table_big;
// What this Thread's context holds, as a sheet over the Thread: the ring chart, the parts and the turns, from the tray's `View report`.
mod context_report;
// A file that an answer names in code, as a chip with its name and its lines (b3265).
mod file_chip;
// The Thread is drawn again by itself when a folder that was slow has said which of the files that its words and offers name are there.
mod late_links;
/// The folder that the chips of files hold for the Thread `of`: what a test of the window that closes Threads asks, from outside the Thread's own module.
#[cfg(test)]
pub(crate) fn file_folder_kept(of: gpui_kit::EntityId) -> Option<PathBuf> {
    file_chip::kept_root(of)
}
/// How many Threads the chips of files hold a folder for: a window that opens and closes Threads in turn keeps as many as it has open, whatever it has closed.
#[cfg(test)]
pub(crate) fn file_folders_kept() -> usize {
    file_chip::kept_roots()
}
// The question that a press on a link of another computer asks first, `Open external link?` (b3266).
mod link_ask;
// The field that changes what was said already, as Cursor's composer does: a queued message taken back, or the goal written again, with the words in the empty field, the banner over
// the card and the Cancel that puts it all back where it stood (`b3285`).
mod edit_session;
// What a queued message that is taken back into the field leaves there: the draft that stood in it, held apart with its files and its caret, and given back when the session is over.
mod edit_apart;

// The listening strip over the field while dictation is on, as Cursor's voice input has it: a live chart of the microphone, the words so far, and `Cancel recording`,
// `Stop recording` and `Send voice input` (`b3286`).
mod dictation_bar;
// The words of a talk are written where the talk began, at the place the person was at, or kept for the person to put in (`dictation_seat.rs`, `dictation_kept.rs`).
mod dictation_seat;
mod dictation_kept;
// The corrected words of a person put into the words of a talk, and the offer to keep a correction made by hand to them (`dictation_terms.rs`).
mod dictation_terms;
pub(crate) use dictation_seat::{Dictated, Wrote};
mod call_strip;
pub(crate) mod voice_orb;
mod call_gear;
mod call_screen;
mod call_field;
mod call_fold;
mod voice_call;
pub(crate) use voice_call::voice_agent_of;
// What one reply that was written for several Threads asks of this Thread, and the one way it is handed over (`reply_group`, `workspace/reply_sheet.rs`).
mod reply_say;
pub(crate) use reply_say::{reply_as_said, reply_file, Handover as ReplyHandover};
#[cfg(test)]
pub(crate) use voice_call::{forget_spoken, spoken};
// The way that the wave begins a conversation in follows a choice at once (`render::call_way_chosen`): the window tells it when the settings change, and a test of the window reads the way that a press would begin in.
pub(crate) use render::call_way_chosen;
#[cfg(all(test, feature = "offscreen"))]
pub(crate) use render::{call_is_hands_free, call_way_forgotten};
// The screen button of the field's bar and what it asks before anything is given: a window or a whole screen shown to this Thread's agent, on the person's yes (`screen_share.rs`, `screen_choose.rs`,
// `screen_offer.rs`, `screen_card.rs`; the state of a share is `screen::attended_ui`, which holds no window).
mod screen_ask;
mod screen_card;
mod screen_choose;
mod screen_offer;
mod screen_share;
mod screen_strip;
// The Thread's middle while a conversation is held with a window shown to the agent: what the agent saw, the ring over it and what it did, with the window and the right to work at the head (`voice_screen.rs`).
mod voice_screen;
// The same in a scripted run, where no station stands: a controller of the run's own and the steps that say what the lease would (an offscreen build only; `screen_script.rs`).
#[cfg(feature = "offscreen")]
pub(crate) mod screen_script;
// The quiet line of tips under the field of the empty Thread, and the cross that sends it away (b3395).
mod tips;
// `/shell LINE`: the line is asked of the agent in words, which runs it in its own terminal by its own leave (b3392).
mod shell_line;
// The two chords of the field that Cursor's Composer has for its menus: the next level of how much the agent thinks, and the menu of the access (b3291).
mod field_keys;
// What the Thread does with a press by itself in the state it is in, asked as a dry run for `Explain a shortcut`.
mod key_reads;
// A failed turn that wrote something offers `Continue` beside `Try again`: what the turn wrote is read off the Thread's rows (b3290).
mod failed_continue;
// `Mark as unread` on a Thread: where the read mark stands goes back over the work of the last turn, so that its `New` line comes back (b3289).
mod mark_unread;
// The spell check of the field: a line under the words that the system's dictionary calls wrong (the switch `spell_check`).
mod view_spell;
// The first rules file of a project: where an agent's own `/init` cannot run from the Thread, the line under the field of the empty Thread offers to have the file written (b4769).
mod rules_offer;
// What a Thread does with the keyboard when it is let go (the window forgets its fields).
mod keys_let_go;
// `Stop the agent` by name: the palette and the menu bar press the button's own Stop, and the one question of whether there is anything to stop.
mod stop_by_name;
pub(crate) use stop_by_name::StopDoor;
// `Compact context` by name: the palette asks the ring's tray's own question and makes the tray's own press.
mod compact_by_name;
pub(crate) use compact_by_name::{Blocker, CompactDoor};
// What the ring of the context shows while a turn runs: the reading of the log, taken in no oftener than once a second and not for a change under one in a hundred of the window.
mod ring_calm;

// The scale that the conversation is set on. Every room between rows, every padding and every gap is one of these five steps, so
// that the rhythm is the same wherever it is looked at: a tight list (S1), the gap inside a row (S2), the gap between the rows of a
// turn (S3), the margin of the column (S4) and the gap between turns (S5). Sizes and radii are chosen once, here, for the same reason.
const S1: f32 = 4.0;
const S2: f32 = 8.0;
const S3: f32 = 12.0;
const S4: f32 = 16.0;
const S5: f32 = 24.0;
/// What the list keeps clear under its last row: the gap between turns, and no less than the strip of facts reaches over the field (`foot_chips::STRIP`). The strip stands out of the
/// flow, on the field's top edge, so a last row that has no room of its own under it (a card) lay behind it where the list kept less than the strip is high (b2254).
const END: f32 = if foot_chips::STRIP > S5 { foot_chips::STRIP } else { S5 };
/// The widest the column of the conversation is (Cursor's 780): a pane that is wider than this keeps the column in its middle instead
/// of stretching the lines. A pane that is narrower has all of it.
const COLUMN: f32 = 780.0;
/// How big what is said is, and how far apart its lines are (a multiple of its size). These are the numbers of Cursor's glass window, which the
/// owner chose over its classic ones on 2026-10-23 (`build14_thread_type`, way B): the conversation's text is 15 points on a line of
/// 24 (1.6). (The classic window's 14 on 22.4 stood here from r62, and the 13 on 1.5 before it.) Cursor sets its letters 0.24 points closer
/// than GPUI can, so a line holds a few characters fewer here than in Cursor: that is not made up for. This is the Thread's alone: the prose,
/// what the user said, a thought's words, the field and what the Thread shows while it loads, fails or is empty (`chat_states`, which reads
/// this size and the two below and keeps none of its own) are set in it, and nothing outside the Thread reads it. GPUI draws a line at a whole
/// number of points, so the line that is really drawn is `PROSE_LINE_DRAWN` (which is 24 and the line itself at these numbers).
pub(crate) const PROSE: f32 = 15.0;
const PROSE_LINE: f32 = 1.6;
/// The line of the prose as it is drawn, in whole points (`field::LINE` and the places that need a whole number read it). At 15 on 1.6 it is
/// the line itself, 24; the rounding stays so that a size whose line has a fraction is still told as GPUI draws it.
const PROSE_LINE_DRAWN: f32 = (PROSE * PROSE_LINE + 0.5) as i32 as f32;
/// The room between the blocks of what is said (a paragraph, a list, a heading's section, a code block) and between the paragraphs of a thought:
/// Cursio's own number, 16 points. It was set to the block gap that Cursor's glass window drew then (`--conversation-block-gap`, 16 px, the same
/// in its classic one, so it did not move with the type); Cursor's later builds do not set that gap any more, so nothing keeps this number in
/// step with Cursor. The library sets it between the blocks that it sets itself (`prose_style`), and the rows that Cursio cuts an answer into
/// stand this far apart, so that a long answer is the same whether it is one row or many.
const BLOCK_GAP: f32 = 16.0;
/// The room under a heading, to the block that it heads: Cursio's own, 4 points, a step of the S scale (it was set to the `heading-after` of Cursor's
/// glass window then, which Cursor's later builds do not set any more). A heading belongs to what stands under
/// it, so the two stand nearer than two blocks do (`BLOCK_GAP`); a block under a heading is the first of its section, whatever it is (a heading under
/// a heading is a subtitle under a title). One rule for an answer that is one row of the list, one that is cut into a row for each block, and the body
/// of a fold (`code_blocks::gap_between`), because the library has no gap of its own for a heading and Cursio stacks the blocks itself.
const HEADING_AFTER: f32 = S1;
/// The room over a heading, from the block before it: the block gap and a step of the heading's own, `S2`, so that it stands nearer the words that it
/// heads than the words that it follows (Cursor's glass window had none then: 16 over it). A heading under a heading has `HEADING_AFTER`, as every block under one has.
const HEADING_BEFORE: f32 = BLOCK_GAP + S2;
/// The room between a paragraph and the list under it: Cursio's own, 8 points, a step of the S scale (it was set to the `list-before` of Cursor's glass window then, which
/// Cursor's later builds do not set any more; the room between the items of the list is `LIST_GAP`). A list belongs
/// to the words that bring it in (`The steps:`), so it stands nearer them than a block does from the next (`BLOCK_GAP`); the list under any other block (a quotation, a block
/// of code, a fold, a rule) stands a block gap from it, and under a heading `HEADING_AFTER`. The same rule for an answer that is one row, one that is cut into a row for each
/// block, and the body of a fold (`code_blocks::gap_between`).
const LIST_BEFORE: f32 = S2;
/// The room between the items of a list that Cursio draws itself (the top-level lists of an answer): Cursio's own, 8 points, a step of the S scale (it was set to
/// the list item gap of Cursor's glass window then, which Cursor's later builds do not set any more; before that it was S1, a tight list). On a line of 24 it is a
/// third of a line, and still tighter than the blocks.
const LIST_GAP: f32 = S2;
/// The room under a list, from its last item to the block that follows it: Cursio's own, 18 points, two over a block gap (it was set to the `--conversation-list-after-gap`
/// of Cursor's glass window then, which Cursor's later builds do not set any more), so that a list is closed off before
/// the words go on (the room before it, `LIST_BEFORE`, and between its items, `LIST_GAP`, are 8). It is for every block that is not a heading: a heading keeps the room that it has over
/// what it follows (`HEADING_BEFORE`). The same rule for an answer that is one row, one that is cut into a row for each block, and the body of a fold (`code_blocks::gap_between`).
const LIST_AFTER: f32 = 18.0;
/// How big code and what a tool printed are: in the mono font, a point under the prose and under the title of a row (`THREAD_ROW`). The mono words that stand in the line of a row (the
/// name of a server's tool, a query, a command) keep this size beside a verb of 15: the line gives every piece the one height, so they stand in one box.
const CODE: f32 = 14.0;
/// `CODE` at the size that the person asked for (`font.code_size`: 100 per cent, which is 14, as it always was). What a row of code is set at, and the height of its lines, are made of this.
fn code_text_size() -> f32 {
    CODE * crate::code_look::share()
}
/// How big the title of a row of what the agent did is, and the small print under and beside the rows, in the Thread. A row of a tool is the size of the prose, 15: Cursor sets both by the
/// one size of its conversation, and the row stands on the same line of 24 there (its box here is 26, `rich::TOOL_BOX`, a point of room over the line and a point under it). The small print
/// has the two sizes of Cursor's own scale that the Thread uses: `THREAD_META`, its `base`, 13, for what a card's rows count and what a turn says of its time, and `THREAD_SMALL`, its
/// `sm`, 12, for the name over a message. `ROW` and `META` below are NOT the Thread's alone (the new Thread's room, the lists of offers, the menus, the chips under the field, the
/// strips docked on the field (the plan, the goal, the queued lines, the agents, the working line), the strip of the history, the cards and the tips read them) and are not changed: a
/// size that only the Thread needs has a name of its own. What is docked on the field keeps the field's small print, so that a stack of strips has one size.
pub(crate) const THREAD_ROW: f32 = 15.0;
pub(crate) const THREAD_META: f32 = 13.0;
const ROW: f32 = 12.0;
const META: f32 = 11.0;
/// The smaller size of the Thread's small print, a point under `THREAD_META`: Cursor's `sm`, 12 on a line of 16, which it gives to the name that stands over a message.
const THREAD_SMALL: f32 = 12.0;
/// The height of the pill, which is the one shape of what is small (a chip, a status, a count).
const PILL: f32 = 24.0;
/// The height of a chip in the strip under the field, and of what is small beside it. The controls of the bar in the card are
/// `slots::HEIGHT`, the Send button's.
const CHIP: f32 = 26.0;
/// The widest the chip of the computer is in the strip under the field: a longer NAME is cut (`strip::computer_words_apart`), so that the state word after it (`Reconnecting…`,
/// `Disconnected`) is always whole, and the menu has all of the name. 140 held the name alone and cut the state word of even a short name.
const COMPUTER_MAX: f32 = 240.0;
/// How many characters of the note under a value the menu of a setting shows: it is one line in a menu that is 320 points wide at most.
/// (The menus of the model and of the mode do not cut a note: they wrap it or have it as a tooltip.)
const MENU_NOTE_WORDS: usize = 42;
/// How high a row of one line is in a menu of the kit: the row of every menu (`controls::MENU_ROW`, which with the gap the kit puts between
/// rows is the pitch of all of them). A row of a menu that Cursio draws is at least this high, so that a line is a line whatever is said
/// of it, and a script or a test reads the height of a row as the number of lines it has.
const MENU_ROW: f32 = crate::controls::MENU_ROW;
/// How big the name of a value is in a menu (a model, a level, a mode), and the line it is set on where a second line stands under it.
const MENU_WORDS: f32 = 12.5;
const MENU_WORDS_LINE: f32 = 18.0;
/// How high a line of the small print of a menu is: given, so that how tall a note is says how many lines it has.
const MENU_SMALL_LINE: f32 = 15.0;
/// How wide the menu of the model is: it holds the longest of the names of models that agents have, and no more.
const MODEL_MENU_MIN: f32 = 260.0;
const MODEL_MENU_MAX: f32 = 340.0;
/// How wide the menu of the mode is: a note is ONE line, cut with an ellipsis where it is longer (`mode_rows::menu_row`), and the column of the words stands after the picture, 24 points
/// in (the picture and its gap), so the menu is 24 wider than it was when the note stood under the picture (352): a note has the room it had.
const MODE_MENU_MIN: f32 = 260.0;
const MODE_MENU_MAX: f32 = 376.0;
/// What the padding of a row and the place of its check take of the width of a menu: a line of words is told how wide it may be (a
/// menu is as wide as its widest row, and a row that is told nothing is as wide as its words are long).
const MENU_ROW_AROUND: f32 = 44.0;
/// The dot of a mode that no card names a kind for (`controls::card_kit::DOT`). How wide the note of a mode may be is `mode_rows::note_most`: what is left of the menu when the
/// padding, the picture and its gap are taken.
const MODE_DOT: f32 = crate::controls::card_kit::DOT;
/// The marker of a chip of an option that is on, or of a mode that edits without asking: the size of the dot of a mode in its menu.
const CHIP_MARK: f32 = MODE_DOT;
/// How many characters of the command that failed its suggestion shows (the one line it begins with): a longer one is cut in its words, and the cross at the row's end is never pushed out.
const SUGGESTION_COMMAND: usize = 26;
/// The switch of a row of a menu, as wide and as high as the small switch that Settings draws, and how far its thumb is from its edge.
const SWITCH_W: f32 = 28.0;
const SWITCH_H: f32 = 16.0;
const SWITCH_INSET: f32 = 2.0;
/// How wide a menu of an option is at the most: what it says of the option, under its name, is as wide as that leaves.
const OTHER_MENU_MAX: f32 = 320.0;
/// The brain that follows the name of a model that thinks (one of the pictures a mark can have, as the shield is), and how big it is.
const BRAIN: &str = "cursio/mark-brain.svg";
const BRAIN_SIZE: f32 = crate::controls::ICON_SMALL;
/// The height of the bar of the find (Command-F) that is set over the conversation.
const FIND_BAR: f32 = 34.0;
/// The width of a Thread from which the bar of the find has its three switches beside the field: the sign, the field with a place to type in, the button that
/// empties it, the count (`Invalid pattern` at its longest), the switches, the two arrows and the close need that much. A narrower Thread has the switches in a
/// row of their own under the field (b2675), and its bar is that much higher.
const SWITCHES_BESIDE: f32 = 480.0;
/// The height of that row of switches.
const SWITCH_ROW: f32 = 28.0;
/// How many lines of a change are shown before the way to all of them.
const CUT_DIFF: usize = 12;
/// The room above the first row of the list for the tray of to-dos, which is docked there over the list: its head and the air under it. An open tray asks for the room of its
/// rows as well, as far as it is open (`ChatView::todos_room`), so that what is under it goes down and is not lain over.
const TODOS_ROOM: f32 = rich::todo_tray::HEAD + S2;
/// The most rows of the card of what a turn changed that are shown, once the person has asked for them all: the rest are counted.
const MOST_EDITED: usize = 100;
/// The most lines of what a step printed that are shown.
const MOST_DETAIL: usize = 48;
/// The most files that go along with one message.
const MOST_FILES: usize = crate::chat::MOST_FILES_WITH_A_MESSAGE;
/// What the chat says when something the user did could not be said to the agent, and why (see `ChatView::tell`).
const NOT_SENT_RECONNECTING: &str = tr_const!("not sent: reconnecting");
const NOT_SENT_SIGNING_IN: &str = tr_const!("not sent: signing in");
/// The most commands or files that are offered while a message is written, and how many of them are in sight.
const OFFERS_MOST: usize = 40;
/// Eight, so that the empty `@` of a folder that has a terminal and earlier Threads shows all of the ways to name something it has (the diff, the branch, the terminal,
/// the folder, a symbol, a link, the git and the Threads: seven rows left the last of them under the edge, b1808).
const OFFERS_SHOWN: usize = 8;
/// How tall a row of the offers is: 24, as a row of Cursor's typeahead (`ComposerSlashMenu`'s `yOl`; its text is 12 and its lines 20 with 2 above and below).
const OFFER_ROW: f32 = 24.0;

/// What is offered while a message is written: the word that is completed, and what goes in its place.
struct Offering {
    word: chat_offer::Word,
    rows: Vec<Offer>,
    /// Which of the rows is one of the commands that only the window has (`slash_doors`), row by row: it stands among the window's own and choosing it runs it, though its row is of the
    /// shape that the agent's are.
    doors: Vec<Option<slash_doors::Door>>,
    /// The row that is chosen: the arrows move it and so does the pointer, so that the list has ONE lit row.
    at: usize,
    /// The first of the rows that are in sight after the pinned ones. It moves only as far as the chosen row needs to stay in sight, so a pointer that takes the choice to another row of the
    /// list never scrolls the list under itself.
    top: usize,
    /// How many rows at the head of the list stay in sight wherever `top` stands: the head of a Thread's passages and the row that adds what was marked, which a list of more than
    /// `OFFERS_SHOWN` rows would scroll out of reach while the newest passage rests (`pinned_rows`). Nothing is pinned in any other list.
    pinned: usize,
    /// Whether the keyboard is on the action at the end of the chosen row (`skill_text`), as against the row itself: Return takes the action, and the arrows that choose give the row back.
    aside: bool,
}

/// How many rows at the head of `rows` the list keeps in sight when it has to scroll: the head of a Thread's passages and the row that adds the ones that are marked. A list that fits
/// in `OFFERS_SHOWN` rows scrolls no row out of sight and so pins none.
fn pinned_rows(rows: &[Offer]) -> usize {
    if rows.len() <= OFFERS_SHOWN {
        return 0;
    }
    rows.iter().take_while(|row| matches!(row, Offer::Quoting(_) | Offer::QuoteAdd(_))).count()
}

impl Offering {
    /// The list for `rows`, with the row `at` chosen and in sight. `was` is where the list began when the same word was offered a moment ago, which it keeps while the chosen row is in it.
    fn new(word: chat_offer::Word, rows: Vec<Offer>, doors: Vec<Option<slash_doors::Door>>, at: usize, was: Option<usize>) -> Offering {
        let pinned = pinned_rows(&rows);
        let mut offering = Offering { word, rows, doors, at, top: was.unwrap_or(0), pinned, aside: false };
        offering.keep_in_sight();
        offering
    }

    /// The first row in sight after the pinned ones moves the least that is needed for the chosen row to be in sight, and never beyond what leaves the last row at the foot.
    fn keep_in_sight(&mut self) {
        let room = OFFERS_SHOWN - self.pinned;
        let last = self.rows.len().saturating_sub(room).max(self.pinned);
        self.top = self.top.clamp(self.pinned, last);
        if self.at < self.pinned {
            return;
        }
        if self.at < self.top {
            self.top = self.at;
        } else if self.at >= self.top + room {
            self.top = self.at + 1 - room;
        }
    }

    /// The places of the rows that are in sight, in order: the pinned rows, then the rows from `top` that the room that is left holds.
    fn in_sight(&self) -> impl Iterator<Item = usize> + use<> {
        let room = OFFERS_SHOWN - self.pinned;
        let (pinned, top, count) = (self.pinned, self.top.max(self.pinned), self.rows.len());
        (0..pinned.min(count)).chain((top..count).take(room))
    }
}

/// A file that goes along with the message that is being written.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Attached {
    path: String,
    size: u64,
    /// How many lines it has, when it is a text that is small enough to have been counted when it was attached: the weight that it adds
    /// to the message, said on its card.
    lines: Option<usize>,
    /// What it stands for when it is not a file of the project but what an `@` mention read for the message (the changes, the terminal,
    /// a page): it is shown as a pill with its name, and it is the file that goes along.
    pill: Option<context::Pill>,
}

/// The most of a file that is read to count its lines when it is attached: a file that is longer is said by its size alone.
const COUNT_LINES_UP_TO: u64 = 1 << 20;

/// How many lines a text has, as an editor counts them (a last line that has no end still counts), or none when what is given is not a
/// text: a NUL among its first bytes is how a file is told from a picture or a program.
fn lines_in(bytes: &[u8]) -> Option<usize> {
    if bytes[..bytes.len().min(8192)].contains(&0) {
        return None;
    }
    let ends = bytes.iter().filter(|&&byte| byte == b'\n').count();
    Some(ends + usize::from(bytes.last().is_some_and(|&last| last != b'\n')))
}

/// The lines of the file at `path`, which is `size` bytes long, when it is worth counting them (a text that is not too long). The file is read on a thread of the disk's own and waited for a moment (`stuck_disk::asked_in`): a file
/// whose folder answered for its size and not for its bytes (a mount that stalls, a file that the system has to fetch first) is a file whose lines are not counted, and the window goes on.
fn count_lines(path: &Path, size: u64) -> Option<usize> {
    if size == 0 || size > COUNT_LINES_UP_TO {
        return None;
    }
    let asked = path.to_path_buf();
    crate::stuck_disk::asked_in("attach", path, move || std::fs::read(&asked).ok().and_then(|bytes| lines_in(&bytes))).flatten()
}

/// `std::fs::metadata` for what a person asked for by hand (a drop, a pick, a paste, a draft that is put back), asked of the disk on a thread of its own and waited for a moment (`stuck_disk::asked_in`): a file in a folder
/// that does not answer is a read that `took too long` (`io_words::why`), goes with nothing and says so, and the window goes on. A folder that has not answered is not asked again while the first question is out.
fn metadata_in_time(path: &Path) -> std::io::Result<std::fs::Metadata> {
    let asked = path.to_path_buf();
    crate::stuck_disk::asked_in("attach", path, move || std::fs::metadata(&asked)).unwrap_or_else(|| Err(std::io::ErrorKind::TimedOut.into()))
}

/// How many of the messages that were sent the arrow up can bring back.
const MOST_RECALLED: usize = 40;

/// The messages that were sent in this chat, oldest first, each with the files that went along with it, and which of them the
/// field holds because the arrows brought it back. It lives as long as the conversation is shown, and is kept apart from what the
/// agent was told: a message that was taken back out of the queue was sent all the same, and comes back to be written again.
#[derive(Default, Clone)]
pub(crate) struct Recall {
    said: Vec<chat::Message>,
    at: Option<usize>,
    /// The files that the arrow put on the field with the message that it brought, when they were not on it already: they leave with
    /// that message, as the arrow goes on to another one or back to an empty field. What was on the field before is the person's, and stays.
    brought: Vec<String>,
    /// The chips that stood in the words of the messages that were sent, by their words: the arrow brings a message back with them (`keep`).
    chips: Vec<(String, Vec<crate::scrollsave::SavedChip>)>,
    /// How many of the oldest messages of `said` come from the project's earlier sessions (`seed_older`) and are not this Thread's own: what this Thread said follows them.
    earlier: usize,
    /// The chips that stood in the words of the field when the Thread was put back in its pane (`carry_over`), by where each stood in those words: the Thread that takes the place writes the same words
    /// with the same chips in them (`restore_after_restart`), and it takes them out of this.
    carried: Vec<crate::scrollsave::SavedChip>,
}

impl Recall {
    /// A message was sent: it is the one that comes back first. What is the same as the one before is not kept twice. A message
    /// of files alone is one, as one of words alone is; one of neither is none.
    fn push(&mut self, text: &str, files: &[String]) {
        self.let_go();
        let text = text.trim();
        if (text.is_empty() && files.is_empty()) || self.said.last().is_some_and(|last| last.text == text && last.files == files) {
            return;
        }
        self.said.push(chat::Message { text: text.to_string(), files: files.to_vec() });
        if self.said.len() > MOST_RECALLED {
            self.said.remove(0);
            self.earlier = self.earlier.saturating_sub(1);
        }
    }

    /// Whether this Thread has said something itself: the messages that came from earlier sessions do not make it one that has.
    fn said_here(&self) -> bool {
        self.said.len() > self.earlier
    }

    /// The words that this Thread sent itself, oldest first.
    fn own(&self) -> Vec<String> {
        self.said.iter().skip(self.earlier).map(|said| said.text.clone()).collect()
    }

    /// The chips that stood in the words of a message that was sent: `field` is the words as the field held them and `chips` are where they stood in it. The message is kept without the white
    /// space at its ends (`push`), so a chip that stood past what is kept is not one.
    fn keep(&mut self, field: &str, chips: Vec<crate::scrollsave::SavedChip>) {
        let words = field.trim();
        let lead = field.len() - field.trim_start().len();
        let chips: Vec<crate::scrollsave::SavedChip> = chips
            .into_iter()
            .filter_map(|chip| {
                let (start, end) = (chip.start.checked_sub(lead)?, chip.end.checked_sub(lead)?);
                (end <= words.len()).then_some(crate::scrollsave::SavedChip { start, end, ..chip })
            })
            .collect();
        self.chips.retain(|(kept, _)| kept != words);
        if !chips.is_empty() {
            self.chips.push((words.to_string(), chips));
            if self.chips.len() > MOST_RECALLED {
                self.chips.remove(0);
            }
        }
    }

    /// The chips that stood in the words of the message that was sent with these words, none when it had none.
    fn chips_of(&self, words: &str) -> &[crate::scrollsave::SavedChip] {
        self.chips.iter().rev().find(|(kept, _)| kept == words).map_or(&[][..], |(_, chips)| chips.as_slice())
    }

    /// `seed_older_with` for words alone, which is how the tests of the list put them.
    #[cfg(test)]
    fn seed_older(&mut self, older: &[String]) {
        let older: Vec<(String, Vec<String>)> = older.iter().map(|text| (text.clone(), Vec::new())).collect();
        self.seed_older_with(&older);
    }

    /// What was typed in the project's earlier sessions (`sessions::earlier_prompts`, `older` is OLDEST first) goes below what this Thread said: at the old end of the
    /// list, each once, and none that this Thread said itself (that one is the newer, and stays where it is). The list keeps to `MOST_RECALLED`: the old ones give way
    /// first, and what the Thread said is never pushed out by them. Where the arrows stand is the same message after it as before. A message that cited passages comes with its chips as
    /// its files, as the session's own record holds them (`cited::sent`); one with the same words as a message that stands in the list is not put twice, and of one with no words the files say which it is.
    fn seed_older_with(&mut self, older: &[(String, Vec<String>)]) {
        let mut put: Vec<chat::Message> = Vec::new();
        for (text, files) in older {
            let text = text.trim();
            let same = |said: &chat::Message| said.text == text && (!text.is_empty() || said.files == *files);
            if (text.is_empty() && files.is_empty()) || self.said.iter().chain(put.iter()).any(same) {
                continue;
            }
            put.push(chat::Message { text: text.to_string(), files: files.clone() });
        }
        let room = MOST_RECALLED.saturating_sub(self.said.len());
        if put.len() > room {
            put.drain(..put.len() - room);
        }
        if put.is_empty() {
            return;
        }
        self.at = self.at.map(|at| at + put.len());
        self.earlier += put.len();
        self.said.splice(0..0, put);
    }

    /// What the field holds is not what was brought back any more, or nothing was: the files that came with it are the field's own.
    fn let_go(&mut self) {
        self.at = None;
        self.brought.clear();
    }

    /// Which message the field holds, when it holds what was brought back and nothing was done to it since.
    fn shown(&self, field: &str) -> Option<usize> {
        self.at.filter(|&at| self.said.get(at).is_some_and(|said| said.text == field))
    }

    /// The files that went along with the message that the arrows stand on; none past the last one, where the field is empty again.
    fn files(&self) -> Vec<String> {
        self.at.and_then(|at| self.said.get(at)).map(|said| said.files.clone()).unwrap_or_default()
    }

    /// The arrow up: what the field holds from now, when the key is the history's and not the editor's. That is when the field is
    /// empty (the last message comes back), or holds what was brought back, with the caret on its first line (the one before
    /// it, and at the oldest it stays). In the middle of a message of several lines the key moves the caret, as it always did.
    fn older(&mut self, field: &str, cursor: usize) -> Option<String> {
        let Some(at) = self.shown(field) else {
            self.at = None;
            if !field.trim().is_empty() || self.said.is_empty() {
                return None;
            }
            self.at = Some(self.said.len() - 1);
            return self.said.last().map(|said| said.text.clone());
        };
        if field.get(..cursor).is_some_and(|before| before.contains('\n')) {
            return None;
        }
        self.at = Some(at.saturating_sub(1));
        self.said.get(at.saturating_sub(1)).map(|said| said.text.clone())
    }

    /// The arrow down: forward again, from what was brought back, with the caret on its last line; past the last the
    /// field is empty, as it was before the arrow up.
    fn newer(&mut self, field: &str, cursor: usize) -> Option<String> {
        let Some(at) = self.shown(field) else {
            self.at = None;
            return None;
        };
        if field.get(cursor..).is_some_and(|after| after.contains('\n')) {
            return None;
        }
        if at + 1 < self.said.len() {
            self.at = Some(at + 1);
            self.said.get(at + 1).map(|said| said.text.clone())
        } else {
            self.at = None;
            Some(String::new())
        }
    }

    /// Escape: what was brought back stays in the field as it is, and is the field's own now, with the files that came with it.
    /// Whether there was something brought back to leave (when there was not, Escape is not the history's).
    fn leave(&mut self, field: &str) -> bool {
        let brought = self.shown(field).is_some();
        self.let_go();
        brought
    }
}

/// Where the end of a text is, as the field counts: its last line, and the characters on it.
fn end_of(text: &str) -> Position {
    let last = text.rsplit('\n').next().unwrap_or_default();
    Position::new(text.matches('\n').count() as u32, last.chars().count() as u32)
}

/// What goes on the end of a draft for `text` to be added to it: the text, with what is needed before it for it to stand
/// apart from what is written, as a paragraph does: a blank line, of which as much as the draft ends with already is
/// not made again. A draft with nothing in it takes the text as it is. A break that the draft ends with is a `\n`, or the `\r\n` of words that came from Windows: either is one.
fn added(draft: &str, text: &str) -> String {
    let ended = draft[draft.trim_end_matches(['\r', '\n']).len()..].matches('\n').count();
    let breaks = if draft.trim().is_empty() { 0 } else { 2usize.saturating_sub(ended) };
    format!("{}{text}", "\n".repeat(breaks))
}

thread_local! {
    /// The claims of the Threads of this app. A list for the whole process held handles that are only good in the app that made
    /// them: the next window test read the terminals of the test before it, whose app was still being taken down, and failed
    /// with "cannot read Terminal while it is already being updated" (`footer_chips_today_...`, 5 runs in 14 of the group,
    /// on the code before and after the split of 2026-10-18). A window is one thread, so a list for each thread is a list
    /// for each app, and the window itself has one app.
    static SESSION_DRAFT_CLAIMS: RefCell<Vec<(String, u32, WeakEntity<Terminal>)>> = const { RefCell::new(Vec::new()) };
}

/// Claims `key` for `pane_id` unless another live Thread already holds that session key and this pane is a fresh (unresumed)
/// Thread whose stand-in returned a duplicate session id.
fn claim_session_draft_key(key: &str, pane_id: u32, is_resumed: bool, terminal: &Entity<Terminal>, cx: &App) -> bool {
    SESSION_DRAFT_CLAIMS.with_borrow_mut(|claims| {
        claims.retain(|(_, _, weak)| {
            weak.upgrade().is_some_and(|other| {
                let t = other.read(cx);
                !t.lost && t.exited.is_none() && t.chat().is_some_and(|log| !log.over)
            })
        });
        if !is_resumed && claims.iter().any(|(k, owner_id, _)| k == key && *owner_id != pane_id) {
            return false;
        }
        if is_resumed {
            claims.retain(|(k, owner_id, _)| k != key || *owner_id == pane_id);
        }
        if !claims.iter().any(|(k, owner_id, _)| k == key && *owner_id == pane_id) {
            claims.push((key.to_string(), pane_id, terminal.downgrade()));
        }
        true
    })
}

/// A picture that was copied: its bytes, and the extension of a file that holds it.
#[derive(Debug, PartialEq)]
struct Picture {
    bytes: Vec<u8>,
    extension: &'static str,
}

/// The picture on the clipboard, when what was copied is one (a screenshot is). Words on the clipboard make it a paste of
/// words, whatever else is with them: what a page copies has both, and the person meant the words.
fn picture_on(item: &ClipboardItem) -> Option<Picture> {
    if item.text().is_some() {
        return None;
    }
    item.entries().iter().find_map(|entry| match entry {
        ClipboardEntry::Image(image) if !image.bytes.is_empty() => Some(Picture { bytes: image.bytes.clone(), extension: image.format.extension() }),
        _ => None,
    })
}

/// How many bytes the picture on the clipboard is, by the rule of `picture_on` and without a copy of it: what a paste weighs before it makes anything of the picture.
fn picture_size_on(item: &ClipboardItem) -> Option<u64> {
    if item.text().is_some() {
        return None;
    }
    item.entries().iter().find_map(|entry| match entry {
        ClipboardEntry::Image(image) if !image.bytes.is_empty() => Some(image.bytes.len() as u64),
        _ => None,
    })
}

/// Whether what was copied is a picture and nothing else is with it (`picture_on`): the question a Terminal pane asks of a paste (b858), in the
/// rule the Thread's field has, so that a screenshot is a screenshot in both and words are words in both.
pub(crate) fn is_picture_alone(item: &ClipboardItem) -> bool {
    picture_on(item).is_some()
}

/// The picture before a row of the offers: what kind of thing it is, as the pill of a mention shows it.
fn offer_icon(offer: &Offer) -> &'static str {
    match offer {
        Offer::Command(_) => assets::COMMAND,
        Offer::Skill(_) => assets::ZAP,
        Offer::Settings(_) => assets::SETTINGS,
        // The picture that the Files tree gives the same name, in its small size (`files_list::icon_small_of`, the one function of the places that draw it at 12 points).
        Offer::File(path) => crate::files_list::icon_small_of(path, false),
        Offer::Folder(path) => crate::files_list::icon_small_of(path, true),
        Offer::Context(chat_offer::Context::Terminal) => assets::PROMPT,
        Offer::Context(_) => assets::GIT_BRANCH,
        Offer::Url(_) => assets::GLOBE,
        Offer::Symbol(_) => assets::FILE_CODE,
        Offer::Git(_) => assets::GIT_BRANCH,
        Offer::Hint(hint) => match hint.word {
            "folder:" => assets::FOLDER,
            "symbol:" => assets::FILE_CODE,
            // The picture of a Thread's own chip, so the row that lists the Threads is not taken for a web page.
            "thread:" => assets::CHAT,
            "git:" => assets::GIT_BRANCH,
            "agent-" => assets::BOT,
            _ => assets::GLOBE,
        },
        Offer::Builtin(_) | Offer::Pick(_) | Offer::Cannot(_) => assets::COMMAND,
        Offer::TerminalOnly(_) => assets::PROMPT,
        Offer::Window(_) => assets::HISTORY,
        // Whose it is: the mark of its agent, as the Sessions card and the search wear it.
        Offer::Thread(earlier) => crate::mark::auto_logo(earlier.product.key()).unwrap_or(assets::BOT),
        Offer::Agent(_) | Offer::Assistant(_) => assets::BOT,
        Offer::Quoting(_) => assets::CHEVRON_LEFT,
        Offer::Passage(_) | Offer::PassageNote(_) => assets::QUOTE,
        Offer::QuoteAdd(_) => assets::PLUS,
    }
}

/// The files or folders that were copied in the Finder, when that is what is on the clipboard: their paths, whatever the clipboard says
/// beside them (the Finder puts their names there as words, which are not what the person means).
fn paths_on(item: &ClipboardItem) -> Option<Vec<PathBuf>> {
    item.entries().iter().find_map(|entry| match entry {
        ClipboardEntry::ExternalPaths(paths) if !paths.paths().is_empty() => Some(paths.paths().to_vec()),
        _ => None,
    })
}

/// What a paste on the quick-entry bar comes to (`bar_paste`).
#[derive(Debug, PartialEq)]
pub(crate) enum BarPaste {
    /// Files that were copied in the Finder, or a copied picture kept as a file among the pasted ones: they go on the bar.
    Files(Vec<PathBuf>),
    /// A picture that cannot go with the message, and the line that says why. The key was the picture's: the clipboard holds no words, so
    /// the field would paste nothing after it, and without the line nothing would show that the paste did anything.
    Refused(String),
    /// Neither: words, or nothing that the bar takes. The field pastes them as it does.
    Words,
}

/// What a paste on the quick-entry bar makes of the clipboard: the files that were copied in the Finder, or a copied picture kept as a file among the
/// pasted ones, or the line that says why a picture is not (it is over the most that goes with a message, or no file could be made of it). Words win over a
/// picture, and files over both, as the Thread's field has it.
pub(crate) fn bar_paste(item: &ClipboardItem) -> BarPaste {
    bar_paste_by(item, |picture| keep_picture(picture, &pasted_dir()))
}

/// `bar_paste` with the way that a picture is kept as a file given, so that a test says a write that fails, or none at all.
fn bar_paste_by(item: &ClipboardItem, keep: impl FnOnce(&Picture) -> std::io::Result<PathBuf>) -> BarPaste {
    if let Some(paths) = paths_on(item) {
        return BarPaste::Files(paths);
    }
    let Some(size) = picture_size_on(item) else { return BarPaste::Words };
    // A picture over the most that goes with a message is not written to the disk: it is weighed before it is copied, and refused in the same words as the Thread's field has.
    if let Some(said) = heavy_picture_words(size) {
        return BarPaste::Refused(said);
    }
    let Some(picture) = picture_on(item) else { return BarPaste::Words };
    match keep(&picture) {
        Ok(path) => BarPaste::Files(vec![path]),
        Err(why) => BarPaste::Refused(not_kept_words(&why)),
    }
}

/// Why a picture of `size` bytes does not go with a message: it is over the most that goes with any message. None where it does, at that most and below it.
fn heavy_picture_words(size: u64) -> Option<String> {
    refusal_words(tr!("Pasted image"), size, false, "")
}

/// What the line says of a pasted picture that no file could be made of: `Pasted image: it could not be kept for the message: the disk is full`.
fn not_kept_words(why: &std::io::Error) -> String {
    let lead = tr!("Pasted image");
    tr_f!("{lead}: it could not be kept for the message: {}", crate::io_words::why(why), lead = lead)
}

/// Paths as words of a message, as a paste of them is: one after the other with a space between, a path that has a space or a quote in it in double quotes, with each quote of it
/// escaped by a backslash (a quote left bare would end the word early). A backslash is left as it is: it is what separates the folders of a Windows path, and `path_of_word` reads
/// every path back as it was all the same (a backslash is no escape but before a quote).
pub(crate) fn path_words(paths: &[PathBuf]) -> String {
    let words: Vec<String> = paths
        .iter()
        .map(|path| {
            let text = path.to_string_lossy();
            if text.contains(|c: char| c.is_whitespace() || c == '"') { format!("\"{}\"", text.replace('"', "\\\"")) } else { text.into_owned() }
        })
        .collect();
    words.join(" ")
}

/// What `path_words` made of one path, read back: the words inside one pair of double quotes with the escape of a quote undone (a backslash before a quote, from the front: a path
/// that has a backslash right before a quote has it twice, and the second is the escape), or the word as it is.
pub(crate) fn path_of_word(word: &str) -> String {
    match word.strip_prefix('"').and_then(|rest| rest.strip_suffix('"')) {
        Some(inner) => inner.replace("\\\"", "\""),
        None => word.to_string(),
    }
}

/// Whether the file is a picture, as the agents that take pictures are given one: by its ending.
pub(crate) fn is_picture(path: &Path) -> bool {
    path.extension().is_some_and(|extension| matches!(extension.to_string_lossy().to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg" | "jfif" | "jpe" | "gif" | "webp"))
}

/// Why a file is not attached, when it is not: it is over the most that goes with any message, or it is a picture (`picture` is set only
/// where the agent takes none, which the window knows from `Event::Takes`). None when it is to go.
fn refusal_words(name: &str, size: u64, picture: bool, who: &str) -> Option<String> {
    if size > chat::MOST_FILE {
        Some(tr_f!("{name} is larger than {} MB, so it was not attached", chat::MOST_FILE >> 20, name = name))
    } else if picture {
        let who = if who.is_empty() { tr!("The agent") } else { who };
        Some(tr_f!("{who} takes no pictures, so {name} was not attached", who = who, name = name))
    } else {
        None
    }
}

/// What the line says of a path that could not be attached because it could not be read: `gone.txt was not attached: it is not there`.
fn not_attached_words(name: &str, why: &str) -> String {
    tr_f!("{name} was not attached: {why}", name = name, why = why)
}

/// What shows over the chip of a picture while the pointer rests on it: the picture, larger than the chip can show it, and under it the
/// name of its file where the chip calls it something else (a pasted picture is `Pasted image`). Where the file is not there any more (a
/// person removed it, a tidy took it, the system cleared the folder that an old message names) the words say so in the place of the picture:
/// the picture of a file that cannot be read is an empty box of the same size.
struct PicturePreview {
    path: PathBuf,
    caption: Option<String>,
    /// What the file is, under the caption: the size of its picture and what it weighs (`peek::facts_words`).
    facts: Option<String>,
    gone: bool,
    theme: Theme,
}

impl Render for PicturePreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        use gpui_kit::{ObjectFit, StyledImage as _, img};
        let picture = if self.gone {
            named(
                div().w(px(280.0)).py(px(S1)).text_size(px(META)).text_color(dim(self.theme)).child(tr!("The picture is no longer on the disk")),
                || "chat-picture-gone".to_string(),
            )
            .into_any_element()
        } else {
            // A file that has the name of a picture and is none (a pointer of Git LFS, a page that a download saved under that name) says so, and is not an empty box.
            let theme = self.theme;
            // Held at the size of the box that shows it and not of its file (`picture_cache::source_fitted`): the card comes with a pointer that rests, and a Retina screenshot is 20 MB of pixels.
            let source = crate::picture_cache::source_fitted(self.path.clone(), (280.0, 200.0));
            img(source)
                .w(px(280.0))
                .h(px(200.0))
                .shaped(Form::Chip)
                .object_fit(ObjectFit::Contain)
                .with_fallback(move || div().w(px(280.0)).py(px(S1)).text_size(px(META)).text_color(dim(theme)).child(tr!("The picture could not be drawn")).into_any_element())
                .into_any_element()
        };
        // The gap from the pointer is part of what a tooltip is given (see `widgets::Tip`).
        div().p(px(12.0)).child(
            div()
                .p(px(S1))
                .shaped(Form::Card)
                .tone(&self.theme, Tone::Floating)
                .child(picture)
                .children(self.caption.clone().map(|name| {
                    named(
                        div().w(px(280.0)).pt(px(S1)).truncate().text_size(px(META)).text_color(dim(self.theme)).child(SharedString::from(name)),
                        || "chat-picture-name".to_string(),
                    )
                }))
                .children(self.facts.clone().map(|facts| {
                    named(div().w(px(280.0)).truncate().text_size(px(META)).text_color(dim(self.theme)).child(SharedString::from(facts)), || "chat-picture-facts".to_string())
                })),
        )
    }
}

/// The tooltip of a picture's chip: the picture itself, and the name of its file where the chip calls it something else (see `PicturePreview`).
fn picture_tip(path: PathBuf, caption: Option<String>, theme: Theme) -> impl Fn(&mut Window, &mut App) -> gpui_kit::AnyView + 'static {
    move |_, cx| {
        let (path, caption) = (path.clone(), caption.clone());
        // Looked at when the pointer has come to rest and the larger picture is asked for, not at each frame of the row, and asked on a thread of its own and waited for a blink (`stuck_disk`): a picture on a
        // mount that does not answer is not known to be gone, and the preview is made for it (its own reading is on another thread).
        let gone = crate::stuck_disk::exists_in("picture", &path) == Some(false);
        cx.new(|_| PicturePreview { path, caption, facts: None, gone, theme }).into()
    }
}

/// Where the pictures that were pasted are kept: in the folder of Cursio's own data, which nothing clears but the cap of `kept_pictures`. They were
/// among the temporary files of the user, which the system clears in time, and a message that was sent keeps only the path of its picture.
fn pasted_dir() -> PathBuf {
    crate::kept_pictures::pasted_dir()
}

/// Where what an `@` mention read (the changes, the terminal, a page) is kept, the same way.
fn context_dir() -> PathBuf {
    // In a test build it is the one that `chat::context_dir()` names, which goes when the test process ends.
    #[cfg(test)]
    return crate::chat::context_dir();
    #[cfg(not(test))]
    std::env::temp_dir().join("cursio-context")
}

/// A pasted picture as a file in `dir`, which is what goes along with a message (and what a dropped picture already is).
/// It is named by what it is made of, so that the same picture pasted twice is the one file, and is private to the user:
/// a screenshot is not for others to read. A file of that name that is not whole (a write that was cut short) is written again.
/// A TIFF or a BMP is kept as a PNG (`picture_png::in_png`), and as it came where it cannot be read.
/// Among the temporary files, where everyone can write, another user can make the folder first: one that is not the user's own or
/// that others can write in is refused, before anything is read from it or written in it.
fn keep_picture(picture: &Picture, dir: &Path) -> std::io::Result<PathBuf> {
    let made = picture_png::in_png(picture);
    let picture = made.as_ref().unwrap_or(picture);
    let path = keep_file(&picture.bytes, "pasted", picture.extension, dir)?;
    // It is the newest picture of its folder, and the folder is held to its cap (`kept_pictures`).
    crate::kept_pictures::kept(&path, dir);
    Ok(path)
}

/// Whether this file is a picture that was pasted into the field (`keep_picture`): it is in the folder of those, under the name that the
/// window made for it. A message that was sent before the pictures were moved to the folder of the data names a file in the old folder, and
/// that is a pasted picture too.
fn is_pasted(path: &str, dir: &Path) -> bool {
    let path = Path::new(path);
    path.parent().is_some_and(|parent| parent == dir || parent == crate::kept_pictures::old_pasted_dir())
        && path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with("pasted-"))
}

/// What each file of one message is called on its card where it is a picture that was pasted. The window made its name from what the
/// picture is made of (`pasted-49bc0fdce6a1.png`), which says nothing to the one who pasted it: the card says `Pasted image`, and
/// `Pasted image 2`, `Pasted image 3` for the ones after the first, in the order they stand, so that the first keeps its name when
/// another comes. Every other file is none: it is called by the name it has. The tooltip of the picture says the real one (`media_row::caption`).
fn pasted_names(paths: &[&str], dir: &Path) -> Vec<Option<String>> {
    let mut seen = 0;
    paths
        .iter()
        .map(|path| {
            is_pasted(path, dir).then(|| {
                seen += 1;
                if seen == 1 { tr!("Pasted image").to_string() } else { tr_f!("Pasted image {seen}", seen = seen) }
            })
        })
        .collect()
}

/// What a line of words calls one file: the name of its file, but a picture that was pasted is `Pasted image`, as its chip says (`pasted_names`), and not the hash
/// that its file is named by, which the person never saw.
fn called_in_words(path: &Path) -> String {
    let own = || path.file_name().map_or_else(|| path.to_string_lossy().into_owned(), |name| name.to_string_lossy().into_owned());
    path.to_str().and_then(|text| pasted_names(&[text], &pasted_dir()).pop().flatten()).unwrap_or_else(own)
}

/// What goes along with a message as a file in `dir`, named `stem-` and what it is made of: see `keep_picture`, which is this for
/// a picture, and is the way of every file that the window makes for a message.
fn keep_file(bytes: &[u8], stem: &str, extension: &str, dir: &Path) -> std::io::Result<PathBuf> {
    use std::io::Write as _;
    use crate::os_fs::{DirBuilderExt as _, OpenOptionsExt as _};
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    let folder = std::fs::symlink_metadata(dir)?;
    if !crate::os_fs::is_own_private_folder(&folder) {
        return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "the folder for pasted pictures is not the user's alone"));
    }
    // The parts that a keeping cut off with its process left in this folder go at the first keeping into it, if it is one of the window's own (`part_sweep`).
    part_sweep::sweep_once(dir);
    let mut hasher = DefaultHasher::new();
    bytes.hash(&mut hasher);
    let path = dir.join(format!("{stem}-{:012x}.{extension}", hasher.finish() & 0xffff_ffff_ffff));
    if std::fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() == bytes.len() as u64) {
        return Ok(path);
    }
    // Whole or not at all, as `install::rewrite` writes a file: the bytes go to a file of their own beside it, which takes the name by a
    // rename, so that a write that is cut short (a full disk, a crash) leaves no half of a file under the name that a chip stands for.
    // What is under the name already (the half that an older write left, a link) is replaced by the rename and not followed. Not synced to
    // the disk: a sync of 20 MB is what a paste would wait for, and a file that a crash left short is written again (its size is not the bytes').
    static MADE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let staging = dir.join(format!(".{stem}-{}-{}.part", std::process::id(), MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&staging)
        .and_then(|mut file| file.write_all(bytes))
        .and_then(|()| crate::os_fs::rename_over(&staging, &path));
    if written.is_err() {
        // A Windows does not take away a part that a program holds (a virus scanner that is looking at it): it is kept for the next write of the process to ask for again. No other
        // write names it (the number is this one's), and nothing sweeps the folder's hidden files, so it would stay for good otherwise.
        crate::atomic_file::take_away(&staging);
    }
    written?;
    Ok(path)
}

/// `keep_file` for a file among the temporary files (`context_dir`): what an `@` mention read, a text that was pasted as a chip, the picture of an element.
/// A Windows does not clear that folder by itself, so it is held to `kept_pictures::MOST_TEMP_BYTES`: the file that was kept, or asked for again, is the newest of its
/// folder, and the one that was used longest ago goes once the folder weighs more.
fn keep_context_file(bytes: &[u8], stem: &str, extension: &str, dir: &Path) -> std::io::Result<PathBuf> {
    keep_context_file_within(bytes, stem, extension, dir, crate::kept_pictures::MOST_TEMP_BYTES)
}

/// `keep_context_file` with the weight that the folder may have.
fn keep_context_file_within(bytes: &[u8], stem: &str, extension: &str, dir: &Path, most: u64) -> std::io::Result<PathBuf> {
    let path = keep_file(bytes, stem, extension, dir)?;
    crate::kept_pictures::held_to(&path, dir, most);
    Ok(path)
}

/// What `keep_file` does where a program holds the file that it is to replace or the part that it made for it (a viewer, a virus scanner): what it tells, and what is left in the folder.
#[cfg(all(test, windows))]
mod keep_file_held_tests;

/// What the conversation asks of the window.
pub enum ChatEvent {
    /// The keyboard came to the field.
    Focused,
    /// The session that could not be shown is wanted in the agent's own screen (see `chat_states`).
    OpenTerminal,
    /// A conversation that is new is wanted in the place of one that could not go back to its session.
    NewChat,
    /// The card at the end of a turn that changed files was asked to show the changes (the list of them, which the window has).
    Review,
    /// A message's `Fork from here` button (`msg-fork-{ix}`): branch a new chat pane seeded up to turn `ix`.
    ForkFrom(usize),
    /// Open a localhost / preview URL in the built-in Browser dock.
    OpenBrowser(String),
    /// The path on a row of a tool (a file that was read or changed) was pressed: show that file in the window's Files.
    OpenFile(PathBuf),
    /// Restart the conversation in-place as a fresh session of the same agent, seeded with the turns before `keep` (`say` is `None`
    /// for the arrow, which puts the message in the field, and `Some((words, files))` for an inline edit's Send). The list was cut
    /// before this is told, and the cut took the messages that waited in the queue with it: `waiting` is the words and the files of
    /// each, in the order they were sent, for the Thread that takes the pane's place to give back in its field (the window cannot
    /// read them in the list any more).
    RestartFrom { keep: usize, say: Option<(String, Vec<String>)>, waiting: Vec<(String, Vec<String>)> },
    /// Quote the selected item in the originating conversation.
    FollowItem(crate::assistant_tasks::follow::FollowSource),
    /// Open, on a row of the roster of the panes this chat started (`family_bar`): go to that pane.
    FamilyOpen(u32),
    /// Stop, on a row of that roster: interrupt that pane.
    FamilyStop(u32),
    /// An answer written under the row of a pane of that roster that asks: type it into that pane.
    FamilyAnswer(u32, String),
    /// A button that a plugin put in the footer was pressed (see `ComposerAction`): the window runs the plugin's command for this pane.
    PluginAction { plugin: String, action: String },
    /// `Resume Thread` in the band of a conversation whose program ended (see `chat_states::ended`): the same agent is started again in
    /// this pane, going back to the session given (none: a new conversation begins in the same place).
    ResumeThread(Option<String>),
    /// `Continue in a copy` on the waiting or failed card of a held session: starts a forked copy (`--fork`) of the session in this
    /// pane's place (`Workspace::fork_thread_here`).
    ForkThread(Option<String>),
    /// The name of the agent in the row over the field of the empty Thread was pressed: the hand-off door that the head of the pane has, at the
    /// place given (the foot of what was pressed).
    HandOff(gpui_kit::Point<gpui_kit::Pixels>),
    /// An offer of the ask of a pane of that roster was pressed (`family_bar`): the window presses it as the Board's card presses the same
    /// offer (`Workspace::family_choose`), and nothing is typed into the pane.
    FamilyChoose(u32, crate::family::Press),
    /// A session of omp was chosen in the window of its sessions (`omp_sheets`): the window goes back to it, in a new tab.
    ResumeOmp(Box<crate::sessions::Past>),
    /// A row of the list of agents was pressed (`agent_list`): the agent's catalogue id, and whether the alt key was held, which asks for the work to go
    /// to a new tab as a hand-off does and not to continue in this pane (`Workspace::pick_agent`).
    PickAgent { id: String, alt: bool },
    /// `Continue from a summary` on the card of a Thread that did not open, and `Switch account` on the line of a limit: the same agent is
    /// started again in this pane's place as a NEW session (a new process, which takes the profile that is the active one now), and this
    /// summary of the Thread stands in its field, not sent (`Workspace::carry_on_in_place`). The text may be empty, where there is nothing
    /// to carry.
    CarryOn(String),
    /// The button of the line over the field that offers the next step of git and GitHub was pressed (`git_bar`): the window does it with the
    /// door that the Changes panel has for it (`Workspace::git_bar_press`).
    GitBar(GitStep),
    /// A typed `/stage` or `/commit`: the window does it for the folder of the Thread and says what it did in a note of the Thread.
    GitAsk(GitAsk),
    /// A press on the card of what a turn did in git: the hash, the commit, the pull request (`git_turn_card`); the window does it with the doors that exist (`Workspace::git_card_pressed`).
    GitCard(GitAct),
    /// The Thread holds links to issues and pull requests, of any repository, that were not looked at: the window reads the ones of its own
    /// remote and keeps what GitHub says (`issue_chip`, `Workspace::issue_chips_read`).
    IssueRefs(Vec<issue_chip::Ref>),
    /// A picture of the Thread was asked to be looked at as large as the window lets it (a double click on a picture, a press on the picture of a
    /// tool's card or of a question, `Open` of the picture's menu is not this): the window opens its sheet over itself (`PictureViewer`).
    ViewPicture(ThreadPicture),
    /// `Install in a terminal` on the card of a Thread whose agent is not installed: the first line of the agent's card is typed into a new
    /// terminal tab and not run (`Workspace::open_tab_with`).
    InstallInTerminal(String),
    /// A star was pressed in the list of models (`model_stars`): the agent's key and ALL the models that are starred for it now, in the order they
    /// were starred. The window writes them to the config (`[model_stars]`) and tells the other Threads (`Workspace::model_stars_changed`).
    ModelStars { agent: &'static str, values: Vec<String> },
    /// `Zoom pane` on the card of a Thread that gave up for want of room (`give_up`): the window gives this pane the whole of its tab.
    ZoomPane,
    /// The sheet of Customize is wanted, on a pill and narrowed to an agent where they are named: `Manage skills...` at the foot of the `/` menu
    /// (the Skills pill, this Thread's agent) and `Customize ...` in the head of the agent's sheet (no pill, that agent). The window opens it
    /// (`Shell::open_customize`).
    Customize(Option<crate::vendors::customize::Kind>, Option<crate::vendors::VendorId>),
    /// `Close done` in the head of the roster (`family_bar`): the panes of it that were done when it was pressed, to be closed as a person closes each. The window
    /// asks again which of them are done still, and says how many it closed (`Workspace::close_done_helpers`).
    FamilyCloseDone(Vec<u32>),
    /// `Review` in the head of the roster once every helper has ended: the Board opens with this Thread's family in front (`Workspace::open_overview`).
    FamilyReview,
    /// A tile of the page that this Thread is was chosen and the agent is not the one the Thread is with (`start_page`): the id of the agent in the catalogue, or
    /// `agent_list::TERMINAL`; `alt` for a new tab. What was typed is in the field already, and goes along. The window makes the choice (`Workspace::pick_agent`).
    PagePick { id: String, alt: bool },
    /// The page of this Thread went: the agent it is with was chosen, and the Thread under the page is the tab now (`Workspace::page_done`).
    PageDone,
    /// A choice about where the work of this Thread runs, in the chip over the field of the empty Thread or under the field while a worktree is made
    /// (`isolation`): the window keeps the choice for the pane, makes the worktree for the first message, and ends the making on a Cancel.
    Isolation(IsolationChoice),
    /// The person carried the card of `Ask on the side`, made it wider or taller, or put it back (`side::grips`): what the hand made of it is in the memory
    /// that the window gave the Thread (`set_side_memory`), and the window writes it to its layout.
    SideCard,
    /// `Implement in a new Thread` under a plan that was decided (`plan_door`): the words that the field of a new Thread of this agent, in this folder, starts
    /// with. The window opens that Thread (`Workspace::implement_plan_in_new_thread`) and sends nothing.
    ImplementPlan(String),
    /// `Done anyway` in the row under the last row of a Thread whose turn a plugin that checks turns holds (`turn_hold`): the window asks the server to let the
    /// turn count done (`Request::TurnRelease`), the one way a hold is let go.
    TurnRelease,
    /// A row of another agent's tab was chosen in the first menu (`agent_tabs`): the agent's catalogue id, the model's value as that agent listed it (none for the row that goes on
    /// with an agent that listed none), and whether the alt key was held (a new tab, as `PickAgent` has it). The window switches the Thread as `PickAgent` does and starts the agent
    /// with the model where the agent's card has a flag for one; where none goes along, the first menu of the new Thread opens by itself (`Workspace::pick_agent_with`).
    PickAgentModel { id: String, model: Option<String>, alt: bool },
    /// The Run button in the head of a block of shell (`run_block`): the lines of the block as they are typed, each ended by Return. The window opens a new Terminal tab in
    /// this Thread's folder and types them there (`Workspace::run_block_in_terminal`); nothing is sent to the agent.
    RunInTerminal(String),
    /// The chip with the folder was pressed, on the new tab's page or in the row over the field of an empty Thread (`build321_new_tab_pickers_work`): the window opens the list of
    /// recent folders under the chip, at the place given (the foot of what was pressed), kept inside this pane (`Workspace::open_picker`).
    FolderMenu(gpui_kit::Point<gpui_kit::Pixels>),
    /// The chip that says where the work runs was pressed, in the same two places: the window opens the list of Computers under it, at the place given.
    PlaceMenu(gpui_kit::Point<gpui_kit::Pixels>),
    /// A row of the arrow beside `Implement in a new Thread` (`plan_door::leaves`): the agent's id in the catalogue and the words that the field of a new Thread of THAT
    /// agent, in this folder, starts with. The window opens that Thread (`Workspace::implement_plan_with_agent`) and sends nothing; the agent of this Thread is the same act as
    /// `ImplementPlan`.
    ImplementPlanWith { agent: String, draft: String },
    /// `Switch anyway` on the card that says what a switch of agent ends (`leaving`): the switch that was asked for, as it was asked (the agent's catalogue id, the model
    /// of the row where there was one, and whether it came from another agent's tab of the first menu). The window makes the switch as `PickAgent` does and does not ask
    /// again for this one; it tells the Thread when it has answered (`ChatView::leaving_answered`).
    SwitchAnyway { id: String, model: Option<String>, from_tabs: bool },
    /// `Resume at 18:40` on the limit line (`resume_at`): the Thread at `row`'s stop is to go on by itself when its limit resets, at `resets_at` (Unix seconds, the time the line
    /// offered). The window makes the plan and remembers the ask (`Workspace::resume_at_reset`); what it answers is `ResumeState`, asked at the next frame.
    ResumeAtReset { thread: String, row: usize, resets_at: i64 },
    /// `Cancel` on the line that says `Resuming at 18:40`: the ask of this conversation is taken back.
    CancelResume { thread: String },
    /// The right button was let go on the Thread where nothing inside it took the press (the room that no row fills, the strip between two rows, what is round the field, the foot):
    /// the window opens the menu that a Terminal's right button opens, at the place given (`Workspace::open_pane_menu`). A message, a block of code, a picture, a link and a row keep
    /// their own menus, and the field keeps the system's.
    PaneMenu(gpui_kit::Point<gpui_kit::Pixels>),
    /// `Continue all 3` on the strip of a Thread that a restart cut (`continue_where`, b2414): every Thread of the window that the restart cut and that is offered `Continue where it
    /// stopped` still is told its words, one after the other, two seconds apart (`Workspace::continue_all_cut`). Nothing is ever sent by itself: this is a press.
    ContinueAllCut,
    /// The settings of this Thread's agent were asked for at one of the four doors of a Thread (`/settings` typed, the row of the list under the field, the row of the head's menu and the row of
    /// the palette): the window opens Settings on the page of that agent, over this Thread, so that a person does not leave it (`Shell::open_agent_settings`). omp has its own sheet and says
    /// nothing of this.
    AgentSettings(crate::vendors::VendorId),
    /// The pencil on the thumbnail of a picture that goes along with what is being written (`media_row`): the window opens the sheet of the picture for drawing on it
    /// (`Workspace::open_markup`), and what is drawn goes in the field in the picture's place (`ChatView::replace_attached`).
    MarkUp(PathBuf),
    /// The cross of the line of tips under the field of the empty Thread was pressed (`tips`): the window writes the setting `show_tips` off, as the switch of the settings does, and tells
    /// the Threads that are open (`Workspace::tips_dismissed`). The Thread that was pressed has stopped showing the line already.
    TipsOff,
    /// The button `Checkout {branch}` of the line over the field, or the choice that it asked for (`Stash`, `Commit`, `Discard`): the window takes the folder of this Thread back to `branch`
    /// (`Workspace::git_checkout`) and tells the Thread what came of it (`ChatView::checkout_answer`).
    Checkout { branch: String, way: CheckoutWay },
    /// `Beside` on a row of the roster of the panes this chat started (`family_bar`): that helper has a tab of its own, and the window brings it beside this Thread, into its tab
    /// (`Workspace::bring_beside`).
    FamilyBeside(u32),
    /// `To tab` on a row of that roster: that helper stands in this Thread's tab, and the window takes it out into a tab of its own (`Workspace::break_pane_out`).
    FamilyToTab(u32),
    /// `Stop` on the row of a start that is no pane yet (`family_bar::waiting_row`): the assignment of that id (`dispatch`) is taken back where it still waits, or let go of where it is held for the
    /// person. A start that was sent is not touched. The window does it away from its thread and reads the rows again (`Workspace::dispatch_cancel`).
    DispatchCancel(String),
    /// `/exit` or `/quit` typed in the Thread, or its row of the `/` menu chosen (`slash_doors`, b2399): the window closes this Thread's pane as a press on its own x does
    /// (`Workspace::request_close_pane`), asking first where the agent works or the tab is pinned. Nothing is said to the agent.
    CloseThread,
    /// `Stop` on the row of a workflow run in the card of the agents (`family_bar::run_block`): the window says in the server's record that the person stopped run `id`
    /// (`Request::Workflow` with `Stop`). The helpers that the run started are not stopped by it: each has its own row and its own Stop.
    WorkflowStop(u64),
    /// A level was chosen in the foot of ANOTHER agent's tab of the first menu (`model_menu::next_foot`): the word that the next Thread of that agent starts with, by the key of its card. The window
    /// writes it to the config (`[agent_start.KEY]`, `Workspace::start_word_changed`) and tells the Threads; the Thread that is open is not touched.
    StartWith { agent: &'static str, word: crate::config::StartWord, value: Option<String> },
    /// `/upgrade` in the Thread (`slash_doors::Door::Upgrade`): the window runs the update of the agent whose card has this key, the one that `Update` on the Agents page runs, and says in this Thread
    /// how it went (`Workspace::agent_update_from_thread`). The Thread has looked at the card first: only an agent whose card has an update line asks.
    UpdateAgent(&'static str),
    /// Control-G in the field (`view_editor.rs`): the window is to hand these words, the draft, to the person's own editor, and give back what it leaves (`ChatView::draft_from_editor`).
    EditDraft(String),
    /// A file that words of the Thread name WITH a line (a chip of `src/main.rs:12`, or a link to `src/main.rs#L12`) was pressed: the window shows that file in the Files panel
    /// and brings the line (from 1) into view and picks it, as it does for a path pressed in the output of a pane (`Workspace::preview_open_found_line`). A file with no line is `OpenFile`.
    OpenFileAt(PathBuf, usize),
    /// The pill that says `Reconnecting` has gone on long (`wait_ladder`) and was pressed: the window tries the link now and not after the pause (`Workspace::reconnect_now`).
    ReconnectNow,
    /// The quiet second action of a tile of the page was pressed (`start_page`): the agent `id` opens in `form` this once, whatever its person chose for it. The window makes it
    /// (`Workspace::page_pick_in`); nothing is written to the config.
    PagePickIn { id: String, form: crate::agents::Form },
    /// `Change for new Threads`, the last row of the tools rows of the `+` list (`tools_list`): the window opens Settings on the page Tools over this Thread, where the level is set for the
    /// Threads that are started next (`WorkspaceEvent::Tools`). This Thread keeps the tools it began with.
    ToolsSettings,
    /// A row of the microphone's menu asked for a spoken conversation with this Thread's agent, hands-free where the person chose that row (`voice_call.rs`, `shell/call.rs`).
    Converse { hands_free: bool },
    /// The chip of a passage that was quoted from an earlier Thread was pressed (`view_passages`): the window shows the passage where it was said. It is told the agent and the session by the
    /// record that was kept beside the quote, the Thread's name as it was then (for the words that say it is gone) and the anchor that finds the passage again; it never settles for a near one
    /// (`Workspace::open_quote_source`).
    QuoteSource { agent: String, session: String, name: String, anchor: Box<thread_refs::passages::Anchor> },
    /// A way of the strip of the conversation that is tied to this Thread was pressed (`call_strip.rs`): the window asks the conversation.
    Call(crate::call_panel::CallPanelEvent),
    /// `Get help` on the card of a start that failed or the band of a Thread that ended: the window opens the sheet that explains the connection (`connection_help`), which reads what this Thread shows.
    GetHelp,
    /// An assistant was chosen in the list of `@`: the window shows what would be handed to it and to whom, and hands over only after a press on that card (`Workspace::show_handover`). Nothing
    /// in the field was changed or sent.
    HandOver(Box<Handing>),
    /// A press that is about what another agent would receive, before a switch to it (`handoff_preview`): Shift held on a row of the list of agents asks the window to make what that switch would
    /// send and show it, a pin or a leave-out asks for it again, and `Switch to ...` says which payload the person saw. The window answers with the card (`ChatView::show_handoff_preview`) and makes the
    /// switch only with exactly the payload that was approved (`Workspace::handoff_preview_ask`).
    HandoffPreview { switch: handoff_preview::Switch, ask: handoff_preview::PreviewAsk },
    /// A line `Open with TITLE` of a file chip's menu was pressed (`viewer_lines`): the file that the menu was opened for (the chip's own path, and not what its words find now), and the viewer of the plugin that
    /// was chosen (its id and the viewer's id in its manifest). The window checks that the viewer is still offered for this file, reads the file for it and shows what it drew in the Files panel
    /// (`Workspace::plugin_view_file`); nothing is read here.
    OpenFileWith { path: PathBuf, plugin: String, viewer: String },
    /// `This project` or `All projects` on the card that offers to keep a correction that was made by hand to dictated words (`dictation_terms.rs`): the entry that was offered, and the
    /// project and the computer the words were typed in. The window asks the entries again, and writes the one entry only when the offer still says what is kept
    /// (`Workspace::keep_term`); a press is the only way an entry is written from here.
    KeepTerm { offer: crate::dictation::terms::learn::Offer, machine: Option<String>, project: Option<String> },
    /// The chip of words that were selected in a Terminal was pressed, in the field or in a message that was sent (`view_excerpt`): the file of the quote is the one that was pressed. The window shows the
    /// lines in the Terminal that the words were taken from where that pane still has the same command and the same lines, and says why not where it does not (`Workspace::open_excerpt_source`).
    ExcerptSource(String),
    /// `Make an assistant...` on the card of a range of messages (`range_copy`): the sheet that makes an assistant opens with `role` as the words proposed for what it is for, made from the `picked`
    /// messages of the range and from nothing else. Nothing is made until that sheet is saved, and no model was asked for the words.
    AssistantFromMessages { role: String, picked: usize },
    /// A press on the card of work that the assistant of this Thread would hand to another agent (`delegate.rs`): the window says yes, no or again to exactly what was shown, and nothing is
    /// started by any other way.
    Delegate(DelegateAct),
    /// `Send later…` on the menu of the Send button was chosen (`later_send.rs`): the window asks for the moment in the palette's one line and hands the answer back (`ChatView::later_choose`). Nothing is sent.
    SendLater,
    /// `Make an automation…` in the menu of a message that the person typed (`automate.rs`): the words of that message. The window reads what this Thread is (its folder, agent and Computer), and the settings open
    /// on the form of a new Automation with the draft that the words make (`Workspace::automate_from_message`); nothing is saved until the form is.
    Automate(String),
    /// A line that a plugin added to a menu of words was picked (`plugin_acts`): the line, what it was picked for, the ticket its answer comes back under, and the words that the plugin is given and nothing
    /// else of the Thread. The window checks that the plugin still offers the line, runs its code and gives the answer back (`ChatView::plugin_act_heard`); nothing is changed or sent from here.
    PluginAct(Box<ActAsk>),
    /// `Comment on a part…` on a picture of the Thread, or `Comment on an image…` of the list of the plus (`comment_on`): the window opens the sheet of the picture for choosing a part of it
    /// (`Workspace::open_region`), and the part that is chosen goes into this Thread's draft as a picture (`ChatView::attach_fragment`). Nothing is sent.
    CommentOn(ThreadPicture),
    /// A press on the line under the result of a task that a helper did (`evidence.rs`): its details were opened, so that the window looks at the task again, or a file or a command of them was
    /// pressed, so that the window goes to where it can be read. The window does either only for a result that it told in this Thread.
    Evidence(EvidenceAct),
    /// `Open macOS permissions` in the list of the screen button, where macOS has not let Cursio record the screen (`screen_offer`): the window opens Settings on the page of what macOS lets Cursio
    /// do, as the palette's row of the same name does (`WorkspaceEvent::OpenPermissions`), and the person comes back to the list and opens it again.
    OpenPermissions,
    /// Something was done on the page of the assistant of this Thread, or on the `...` of its head (`assistant_space.rs`): the tab or the way changed, a line was pressed, or the menu was asked for.
    /// The window checks the tie of this Thread again and reads the records again before it keeps or opens anything.
    AssistantSpace(SpaceAct),
    /// One review for all distinct recipients in draft order. The composer still holds the original draft.
    HandOverPair(Box<[Handing]>),
    /// A plain message just went to this assistant. A replay, a tool and a queued command cannot start this watch.
    AssistantPrompt { at: usize, replays: u32, session: String, fingerprint: String },
}

impl EventEmitter<ChatEvent> for ChatView {}

/// A button that a plugin put in the footer of the composer, as the window tells the chat of it: whose it is, what it is called, and
/// which picture. A press is `ChatEvent::PluginAction`; what the plugin answers with can be words put in the field (`add_text`), and
/// nothing is ever sent for the person.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComposerAction {
    pub plugin: String,
    /// The name of the plugin, which the tooltip and the overflow's line say the button is whose.
    pub plugin_name: String,
    pub action: String,
    pub title: String,
    pub icon: &'static str,
    /// What the scripts call the button: `composer-plugin-ID-ACTION`.
    pub probe: String,
}

/// How the button that sends or stops got to be as it is: whether it is lit and whether it stops now, whether the fill it came from was
/// the lit one, and how many changes there were. Each change begins its own animation (see `widgets::eased`), which has to know where the
/// fill came from while it lasts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Morph {
    now: (bool, bool),
    from_lit: bool,
    epoch: u32,
}

impl Morph {
    /// The button as it is drawn now: it is a change from the last look when `lit` or `stopping` is not what it was. Stop rests on the
    /// surface that Send has at rest (it is `lit` only to say that it is not the quiet Send), so a button that was Stop did not come from
    /// the lit fill, and Send that follows it does not fade out of the ink.
    fn look(self, lit: bool, stopping: bool) -> Morph {
        if (lit, stopping) == self.now {
            return self;
        }
        Morph { now: (lit, stopping), from_lit: self.now.0 && !self.now.1, epoch: self.epoch + 1 }
    }
}

/// The look of the window as it is now, kept in step by `ChatView::set_theme`, for what is drawn on every frame out of something that was built
/// once. A card of the footer is built when it opens and its rows are drawn for as long as it stays, and the ground of a menu follows the look as
/// soon as it changes: a row that had kept the theme of the moment it opened read white on white when the look changed under it.
type LiveTheme = std::rc::Rc<std::cell::Cell<Theme>>;

pub struct ChatView {
    terminal: Entity<Terminal>,
    theme: Theme,
    /// What the cards that are open read their colours from on each frame (`LiveTheme`): always `theme`, as of the last `set_theme`.
    card_theme: LiveTheme,
    /// The item that the list is to be shown at once the conversation is told: where the reader was when the pane went to the agent's own screen
    /// and came back (`reading_place`).
    come_back: Option<usize>,
    /// The messages that `come_back` is looked for by once the conversation is told (`reading_place::Anchor`): its number is of the list that was left.
    come_back_by: Vec<reading_place::Anchor>,
    /// Whether the window has been asked for such a place: once, when the session of the conversation is known.
    place_asked: bool,
    /// The font that code and what a step printed are set in.
    mono: SharedString,
    pub(crate) composer: Entity<TextareaState>,
    /// Where the keyboard is when it is in the field to write in.
    pub focus: FocusHandle,
    /// The new tab's page that this Thread is while a person has not chosen what runs in the tab: it takes the place of everything the Thread draws, and the keyboard
    /// handle above is the page's (`start_page`).
    page: Option<start_page::PageState>,
    list: Entity<MessageScrollerState>,
    /// What each row was like when it was last measured: a row that is
    /// different is measured again.
    /// The rows of the list from `from` on: which item and block each is of, and what tells it from what it was.
    rows: Vec<RowEntry>,
    /// Cached blocks of `Item::Said(text)` by item index, so cutting into blocks and allocating `SharedString`s runs only for changed blocks.
    said_blocks: SaidCache,
    /// How much of the answer that is being written is in view, and the task that asks for the next step (`reveal`).
    reveal: reveal::Reveal,
    sigs: Vec<u64>,
    /// How many of the last rows were messages that wait their turn, when it was last looked at: only those can be taken back.
    waiting: usize,
    /// How each item is set among the others, when it was last looked at (see `slots`).
    slots: Vec<Slot>,
    /// From which rows the head of an agent is wanted (see `slots`): the first turn of each run of rows that one agent said, in a Thread that has had
    /// more than one agent. It is `heads::of` of the log, asked again whenever the log changes, and the same in every state of the Thread.
    heads: Vec<usize>,
    /// Whom the conversation was with when it was last looked at, to see that it is somebody else now.
    who: String,
    /// How long the tools took that were seen at work, by their place among the items.
    took: HashMap<usize, Took>,
    /// When each helper's card last held more or other than at the look before, by its place (`subagent_card::note_words`): the helper's last word, which its quiet is counted from.
    helper_spoke: HashMap<usize, subagent_card::Spoke>,
    /// How the calls belong to each other (the calls of child agents are in the call that began the child), when it was last looked at.
    tree: chat_tools::Tree,
    /// How many messages the agent wrote while the reader was away from the end of the conversation.
    unread: usize,
    /// How much of the conversation was told when it was last looked at.
    told: u64,
    /// The steps whose details are shown against what is usual for them, and the thoughts that are open.
    flipped: HashSet<String>,
    /// The session whose kept open rows were last read for this Thread (`open_rows`), so that they are read once and the person's later presses are not undone.
    open_rows_read: Option<String>,
    /// What opens and shuts, as each was when it was last looked at: a change that is seen as it comes is a move, and moves for a moment
    /// (see `motion::Disclosures`). A cell, as the rows look at it while they are built and have the view by `&`.
    moves: RefCell<motion::Disclosures>,
    /// The lines of the queue as they were at the last draw of the strip, and those that left since (see `motion::Queue`).
    queue_moves: RefCell<motion::Queue>,
    /// Where the line of the queue that is carried by hand would land: the line the pointer is over (`view_strips::queue_drag`).
    queue_over: Option<view_strips::queue_drag::Landing>,
    /// The lines of the queue that are picked to be combined into one, by the names that the program gave them (`view_strips::queue_join`).
    queue_pick: view_strips::queue_join::Pick,
    /// The combination whose split waits for a yes, because its words were changed since it was made (`view_strips::queue_join`).
    queue_split_ask: Option<u64>,
    /// The last refusal to combine or split that this window has said, or has found already told when it began (`ChatLog::queue_refusal`).
    queue_refusal_seq: u64,
    /// The focus handles of the stops of the Tab key that are plain elements (see `stops`), by the name that a script knows each by.
    stops: RefCell<HashMap<String, FocusHandle>>,
    /// The lines of work that the user opened or shut, by the place of their first row: what they chose, which is what stays when the
    /// turn is over and the work would be shut (see `Slot::shut`).
    folds: HashMap<usize, bool>,
    /// When the end of a turn was seen to come, by its place among the items: the time of day that is said under the answer. The
    /// turns that were there before the window showed the conversation have none.
    stamps: HashMap<usize, SystemTime>,
    /// What the Thread knows of its own model and effort: the last look, what the person set by hand (that is theirs and has its own note) and the lines that it wrote when the agent changed one (`model_change.rs`).
    model_watch: model_change::Watch,
    /// The switch of agent that waits for the person's word while the card of `leaving.rs` stands (none the rest of the time).
    leaving: Option<leaving::Leaving>,
    /// The reply that a card of the rail handed over, and that waits for the person to say whether it is added after the words that are in the field (`card_reply.rs`; none the rest of the time).
    card_reply: Option<card_reply::Waiting>,
    /// The offer to compact a quiet Thread (`compact_offer.rs`): where the window says whether it offers, and the quiet that was answered.
    compact: compact_offer::Memory,
    /// What the window says the session can do from a message, for the strip under it and the arrow's refusals (`branch_ways.rs`).
    branch_ways: branch_ways::Memory,
    /// What a Task may cost and what this Thread's Task has cost (`budget_guard.rs`): the window pushes the number, and the Thread looks at the cost at each program news.
    budget: budget_guard::Memory,
    /// What the window says of the go-on by hand of the stop at a row, asked while the limit line draws (`resume_at.rs`): none where nothing gave it, which offers nothing.
    resume_source: Option<resume_at::Source>,
    /// What the window says started the run that began this Thread's pane, when an Automation's run did (`started_by.rs`): none where nothing gave it, which says nothing.
    started_source: Option<started_by::Source>,
    /// The assistants that a message can be handed to from this Thread, as the window knows them (`hand_over.rs`): none where nothing gave it, which offers none.
    assistants_source: Option<hand_over::Source>,
    /// Whose Thread this is, where it is an assistant's (`addressee.rs`): none where nothing gave it, which is no assistant's.
    addressee_source: Option<addressee::Source>,
    /// What the page of this Thread's assistant shows, where it is an assistant's (`assistant_space.rs`): none where nothing gave it, which is a Thread with no page.
    space_source: Option<assistant_space::Source>,
    /// Which tab of that page is open, and whether the person has gone on into the conversation.
    room_dispatch: Option<String>,
    assistant_page: assistant_space::Shown,
    /// What the window says the assistant of this Thread is told of who it is (`standing.rs`): none where nothing gave it, which is no assistant's.
    standing_source: Option<standing::Source>,
    /// The reviewed recipient draft may contain inline names even after a refused send.
    handover_words: Option<String>,
    /// Live review of a draft handed to this specific assistant Thread.
    pub(crate) handover_check: Option<std::rc::Rc<dyn Fn(&App, &[String]) -> bool>>,
    /// The note as it was asked at the last frame, and where it is on its way to the agent: it goes in front of one message and is not told again while this Thread stays open (`standing_latch.rs`).
    standing: standing_latch::Latch,
    /// The work that the assistant of this Thread would hand to another agent, and which cards are open (`delegate.rs`).
    delegate: delegate::State,
    /// Where to ask what the window made of the results that were told in this Thread (`evidence.rs`).
    evidence: evidence::State,
    /// The rows that came a moment ago, by their place: what each was when it came, and when. They fade in, once, and only where motion
    /// is wanted (see `note_arrivals`).
    arrived: HashMap<usize, (u64, Instant)>,
    /// Whether there is nothing written yet.
    empty: bool,
    /// Whether the input method had letters marked in the field when the field last told of a step: a composition that it lets go of tells nobody, so the field is read again when the next
    /// key comes and when the keyboard leaves it (`composer_settle`). Shared with the listener of the keys, which asks no Thread anything while it is false.
    composing: std::rc::Rc<std::cell::Cell<bool>>,
    /// Whether the caret of the field is in a block of code, which makes Return a line and Command and Return the key that sends (`view_code.rs`).
    code: view_code::CodeCaret,
    /// Whether the ring was shown round the field (it has the keyboard, and the keyboard is what was used last: `field::ring_shown`), and
    /// how many times that changed: the ring fades from one state to the other, once for each change (see `widgets::eased`). The same
    /// for the send button, which is lit when there is something to send.
    ring: (bool, u32),
    morph: Morph,
    /// What the field says when nothing is written: whom it speaks to, or what it is wanted for.
    says: String,
    /// The card that asks, over the field: what the user did in it so far, where the keyboard is when it is in it, and its field (see
    /// `ask_dock`).
    ask: ask_dock::AskState,
    /// The files that go along with the message that is being written.
    files: Vec<Attached>,
    /// Which of those were not there when the draft came back: they stay as cards that say so, and the message does not go while one is in the field (`draft_missing`).
    missing: draft_missing::Missing,
    /// When the chip of each of those was first drawn, so that one that has just come arrives (`view_offers::arriving`). None until the first frame: a draft that is
    /// restored with its files does not bring them in.
    file_seen: RefCell<Option<Vec<(String, Instant)>>>,
    /// What the rows of files that go along keep from one frame to the next: the room each measured, where its chip `More` stood, and the list that is open (`attach_row`).
    attach: attach_row::Kept,
    /// The card of the picture that a chip or a link of an answer names, while the pointer rests on it or the keyboard is on it (`peek`).
    peek: peek::Peek,
    /// The messages that were sent here, for the arrow up to bring back.
    recall: Recall,
    /// Whether the agent is on this computer, where the files are: a file is sent as where it is.
    local: bool,
    /// What the computer is called that the agent is on, as the settings name it, when it is not this one (the window says so with
    /// `set_machine`): the chain and the chip of the place in the foot row name it, and the strip under that row while its link is not up.
    machine: Option<String>,
    /// What this Mac is called where a Thread says where it runs (`set_this_mac`: the name from `this_mac_name`, as the list of tabs says it).
    this_mac: String,
    /// What is offered for the word that is being written, if there is a word to complete.
    offering: Option<Offering>,
    /// The passages of an earlier Thread that are listed in place of the Threads while one is chosen from (`view_passages`), and how many readings of them were asked for: the answer of an earlier one
    /// is let go.
    passaging: Option<view_passages::Passaging>,
    passage_reads: u64,
    /// What the last frame read of where the field drew the word that is being completed (`view_offers.rs`): none while no list is open, and `Some(None)` where the field had not drawn the word yet.
    offers_read: std::cell::Cell<Option<Option<field::offers_at::Typed>>>,
    /// The read of a skill's file that waits for the words of the skill to go into the field (`skill_text`).
    skill_text: skill_text::Pending,
    /// The sheet of omp's settings over this thread, while it is open (see `omp_settings`).
    omp_sheet: Option<omp_settings::Open>,
    /// The picker over this Thread (omp's sessions, its models), while it is open (see `omp_sheets`).
    picker_sheet: Option<omp_sheets::Open>,
    /// The session that the window of omp's sessions asked this Thread to open last, with how many rows the Thread had then: a note that says it cannot be
    /// opened here but a new tab opens it has the button of that tab, and the window opens that tab by itself, once for the ask (see `notes/new_tab.rs`).
    refused_open: Option<notes::Refusal>,
    /// When Escape was last pressed in the field of a Thread with nothing in it and nothing to stop: a second one soon after opens the
    /// rewind in an omp Thread (omp's `doubleEscapeAction`) and the edit of the last message in the Thread of another agent.
    last_escape: Option<Instant>,
    share_escape: Option<Instant>,
    /// The draft that was put aside with Control-S, while there is one (`draft_stash`): it is brought back into the field once the next message is sent, or at Control-S on an empty field.
    stash: Option<draft_stash::Stash>,
    /// The message or the goal that the field is changing, while it is (`edit_session`): what the banner over the card says, and what Cancel puts back.
    edit_session: Option<edit_session::Session>,
    /// What the strip over the card shows of the dictation that is going on, while this is the Thread that has the keyboard (`dictation_bar`).
    dictation: Option<crate::dictation::Bar>,
    /// Where the words of the talk that is going on go in this Thread, from the moment it began (`dictation_seat.rs`).
    dictation_seat: Option<dictation_seat::Seat>,
    /// The words of a talk that could not go where it began, kept over the field for the person to put in or let go (`dictation_kept.rs`).
    dictation_kept: Option<String>,
    /// The words that the last talk wrote into the field, followed while the person writes on, so that a word put right by hand in them is found (`dictation_terms.rs`).
    dictation_insertion: Option<dictation_terms::Insertion>,
    /// The offer to keep a correction that the person made to those words, while there is one (`dictation_terms.rs`).
    term_offer: Option<dictation_terms::Offered>,
    /// The offer that was pressed, with the words it was for, until the window says how the write went: a write that could not be made gives the offer back (`dictation_terms.rs`).
    term_asked: Option<dictation_terms::Asked>,
    /// What the strip over the card shows of the spoken conversation that is tied to this Thread, while there is one (`call_strip`).
    call: Option<crate::call_panel::Model>,
    /// Whether the button that talks is held, by the pointer or by a key: it outlives the frame that drew it, so that the press that went down in one frame comes up once in another.
    call_held: std::rc::Rc<std::cell::Cell<bool>>,
    /// The field of the message that the person puts together in the conversation, while there is one (`call_field`): another field than the composer, which it never touches.
    call_field: Option<call_field::CallField>,
    /// The press on Edit asked for the keyboard in that field, which is there when the conversation has answered.
    call_focus_pending: bool,
    /// The explanation before a first call is open: it is behind a press on `Details`, and one row without it.
    call_details: bool,
    /// The transcript of the conversation that is on is open under the head: it is behind a press on the picture of lines, and one row without it (`call_strip::lines`).
    call_transcript: bool,
    /// What the gear of the strip is drawn from, while a conversation that has begun is on (`call_gear`).
    call_gear: Option<crate::call_panel::Gear>,
    call_input: Option<crate::speech::providers::Provider>,
    /// Where the words of the conversation that is on can begin: after the row that the Thread ended with when the conversation began (`Some(None)`: it had none), named so that it is still that row
    /// when others are put in before it. The text begins at the first message that the conversation itself said after it (what an earlier conversation said and the agent told late is not it).
    /// None where no conversation that has begun is tied to this Thread (`call_text_row`).
    call_from: Option<Option<crate::chat::filed_rows::RowId>>,
    /// The numbers of the items that the list was last set without, because a line stands for them: the words of a spoken call (`call_fold.rs`, `ChatLog::call_talk`). None in a Thread that has no call.
    talk: Vec<usize>,
    /// The calls whose words the person asked for among the rows, which are not left out for as long as the Thread is open.
    call_shown: Vec<u64>,
    /// When the words of the field last changed: a Backspace on the empty field that comes at once after the one that emptied it is the repeat of that held key, and does not
    /// take a chip off the row (`take_back_chip`).
    last_typed: Option<Instant>,
    /// Whether the words that the field holds are there because the person asked for them as they are (⇧⌘V, or a press on the chip that shows its words in the field): a field is folded over a chip
    /// when it holds `paste_chip::FIELD_FOLD_BYTES` or more (`fold_big_field`), and not these. It is let go of when the field is under that size again.
    field_as_text: bool,
    /// Whether the words of a field of that size could not be folded (the file was refused or could not be written, or the same words are a chip already): they stay in the field and are
    /// not tried again at every frame, until the field is under that size again.
    fold_refused: bool,
    /// Pictures that were not attached because the agent takes none (see `Event::Takes`): each is offered as a path instead, as a pill
    /// over the field, until it is taken, or the message is sent.
    path_offers: Vec<String>,
    /// What is shown while the conversation goes back to a session, and when it cannot (see `chat_states`).
    states: Entity<States>,
    /// The files of the project of the agent, by their paths from where it works: asked for at the first `@`.
    index: Option<Arc<Vec<String>>>,
    /// Where the files in `index` are, and where they are being looked for.
    indexed_for: Option<PathBuf>,
    indexing_for: Option<PathBuf>,
    /// When `index` was read: the next `@` after `INDEX_FRESH` reads the folder again (the files that the agent made since are among them), and the list that stands is used until that is done.
    indexed_at: Option<Instant>,
    /// The folder whose first levels are what `index` holds while the rest of its files are still being read (`want_index`).
    indexed_near_for: Option<PathBuf>,
    /// How long the last whole read of the folder took: the next one waits at least eight times as long (`want_index`), so that a project of hundreds of thousands of files is not walked again every
    /// `INDEX_FRESH` of a person's typing.
    index_took: Duration,
    /// What the searches of the `@` list keep from one key to the next, for the files and for the folders (`file_find::Narrowing`): a key that adds a letter looks at the paths that went with the words
    /// before it and not at the whole list.
    found_files: RefCell<crate::file_find::Narrowing>,
    found_folders: RefCell<crate::file_find::Narrowing>,
    /// What the composer learnt for its `@` and `/` words besides the files: folders, symbols, skills, and what is being read for a pill.
    mentions: context::Mentions,
    /// What the user gave leave to for the rest of this session ("Always allow"): the kinds of call, as `govern::category` words them. A
    /// permission of one of these kinds is answered as soon as it arrives. The window keeps it, not the agent: it is gone with the chat.
    session_allowed_tools: HashSet<String>,
    /// What was answered without the user, and what the user accepted into the plan (see `govern`).
    govern: govern::State,
    /// How much of the conversation a hand-off or a fork carries, and the changes that go with it (see `handoff_bar`).
    handoff: handoff_bar::State,
    /// The run of messages that is being picked to be copied as Markdown, and the card that shows it (see `range_copy`).
    range: range_copy::State,
    /// The first item that is built into a row. In a very long conversation the ones before it are left out until the reader asks for
    /// them (see `chat_msgs::first_from`), so that a conversation of thousands of items costs what its last rows cost. 0 is all of it.
    from: usize,
    /// The reader asked for earlier rows, or a jump went to one: the first built item stays where it is while the conversation grows,
    /// where otherwise the rows at the top are let go as the end moves on (see `sync`).
    widened: bool,
    /// The message that was copied a moment ago, and when: its button says so for a while (see `COPIED`).
    copied: Option<(usize, Instant)>,
    /// The doors out of a plan besides the new Thread of the same agent: the card of `Save to file…` while it is open, and the file that was just written
    /// (`plan_door::leaves`).
    leaves: plan_door::leaves::Leaves,
    /// Where the keyboard is when it is in the buttons under a message, by the row: made when the row is first drawn and kept, because
    /// a place for the keyboard that is made again each frame is never where the keyboard was.
    strips: RefCell<HashMap<usize, FocusHandle>>,
    /// The sheet over the conversation in which a turn is taken back, while there is one (see `undo`), and how many were opened, to tell
    /// a reading that comes for a sheet that was shut since from the one that is wanted.
    undo: Option<undo::Undoing>,
    undid: u64,
    /// Per-hunk accept/reject decisions (`(tool_id, hunk_index) -> HunkState`).
    hunk_states: HashMap<(String, usize), chat_tools::HunkState>,
    /// Footer indices of turns whose changes were marked `Keep All` or reverted.
    kept_turns: HashMap<usize, chat_tools::HunkState>,
    /// Pending confirmation pill when `Go back to here` encounters dirty files that would conflict (`(ix, keep, conflicts)`).
    revert_confirm: Option<(usize, usize, Vec<String>)>,
    /// The files of the turns that a `Go back` cuts are being read and put back off the window's thread (`revert_files_then`): a second press meanwhile does nothing.
    reverting: bool,
    /// The question under a message whose revert was asked for, while what putting the files back would change is read and until the person
    /// answers (see `begin_revert`); and how many were asked, to tell a reading that comes for a question that was let go of since.
    revert_ask: Option<RevertAsk>,
    revert_asks: u64,
    /// His message that is being edited where it stands, while there is one (see `edit_box`).
    editing: Option<Edit>,
    /// The comment of a citation that is being written (`view_cite`): which chip, and the field that holds the words.
    cite_edit: Option<view_cite::CiteEdit>,
    /// Where the list and the keyboard were before a citation took the list to its source, for Back (`view_cite`).
    cite_from: Option<view_cite::CiteFrom>,
    /// The line under the last row that says what holds the answer, and the list it opens (`work_block`).
    work: work_block::Work,
    /// The return of the computer (`returns`) that this Thread has heard, and the turn it found at work (`returned`).
    returned: returned::Returned,
    /// The right-click / `ContextMenu` popup of a message row (`msg-menu`), while it is open.
    msg_menu: Option<MsgMenu>,
    msg_menu_return_focus: Option<FocusHandle>,
    /// Unsent edits of earlier user messages (`ix -> SavedEdit`), kept when an edit box is closed after a change.
    edit_drafts: std::collections::BTreeMap<usize, crate::scrollsave::SavedEdit>,
    /// Message index whose edit box should be reopened as soon as its row is loaded and editable.
    pending_open_edit: Option<usize>,
    /// Context file paths suggested as small quiet chips above the composer before they are attached.
    pub suggested_files: Vec<String>,
    /// Recent failed command `(command, exit_code)` suggested as a small quiet chip above the composer.
    pub suggested_error: Option<FailedRun>,
    /// Suggestions that were already accepted or dismissed in this session.
    dismissed_suggestions: HashSet<String>,
    /// Whether the `ChatLog.todos` Phases & Todos drawer above the composer is expanded.
    todos_open: bool,
    /// Whether the line of the agent's own in the tray over the field is open, and shows a row for each helper (`tray_view.rs`): shut until it is pressed, shut
    /// again when the tray has nothing of the kind to say.
    tray_own_open: bool,
    /// Subagent ids that the user explicitly cancelled from the roster bar.
    cancelled_subagents: HashSet<String>,
    /// What the window keeps of the list of the Thread's helpers and of the side view of one of them (`subagent_list`, `subagent_view`).
    subs: subagent_list::Hold,
    /// The roster of the panes that this chat started (see `family_bar`).
    family: family_bar::Roster,
    /// Cached `(cwd, branch)` for `surroundings` so rendering does not hit the filesystem on every frame.
    cached_branch: Option<(String, Option<String>)>,
    /// The servers that the agent's calls named, read from the rows by `surroundings` so that a frame does not walk the Thread.
    tool_calls: tools_list::Tally,
    /// What the thread is given of Cursio's own tools, in words for the tip of the pill under the field; none where it is given none. Read when
    /// the thread is made: a thread that runs keeps the tools it began with.
    tools: Option<String>,
    /// The level that those words say, which the tools rows of the `+` list count the tools of (`tools_list::tool_rows`).
    tools_level: crate::config::ChatTools,
    /// What a plain thread at the Tools page's level has, in the same words: when `tools == plain_tools` and no other MCP server is active,
    /// the `+` list has no rows for the tools (`ChatView::tools_in_plus`).
    plain_tools: Option<String>,
    /// What the pills over the field know of the changes of the conversation (see `cursor::Pills`).
    pills: cursor::Pills,
    /// Where the rows of the list were drawn the last time: what tells which message of the user sticks to the top (see `cursor::Spans`).
    spans: cursor::Seen,
    /// The copies of the items that the rows in sight are made from, kept for as long as the rows of the log are as they were (see `row_items`).
    row_items: std::rc::Rc<std::cell::RefCell<row_items::RowItems>>,
    /// What is selected in the conversation, in an answer of the agent or in his words, with the bar that floats over it (see `cursor::Picked`).
    picked: Option<cursor::Picked>,
    /// Whether words of the Thread were selected here and the window still holds them: the list stands where it is until they are let go (`selection_holds_the_list`), and goes back to its end then
    /// if it followed it when they were selected.
    selection_holds: bool,
    /// What is selected in his words, which the kit's selection does not hold (see `selection::HisWords`).
    his_pick: Option<selection::HisPick>,
    /// What is selected in the lines of a block of code, which the kit's selection does not hold either (see `code_pick`).
    code_pick: Option<code_pick::CodePick>,
    /// An answer that is read aloud from a paragraph that was chosen with the bar over a selection, or the word about a reading that could not begin (see `read_aloud`). Never more than one in
    /// a Thread, and one in the whole program (`voice::reader::floor`).
    read_aloud: Option<read_aloud::ReadAloud>,
    /// Where the right button went down on the Thread with nothing inside taking it: the menu of the pane opens where the button comes up, if that is not far from here
    /// (`pane_menu_up`). Kept from the press to the release, because a message opens its own menu on the press and leaves the release to bubble up to the root.
    pane_press: Option<gpui_kit::Point<gpui_kit::Pixels>>,
    /// Command-F in the chat: what is looked for and which rows say it (see `find`), the field that it is typed in, and how much of the
    /// conversation was told when the rows were last looked at.
    find: find::Find,
    find_field: Entity<Field>,
    find_told: u64,
    /// The turns of a find over a long Thread that is not over in the time of a frame (`find_go_on`), and whether the list is to go to the match when it is.
    find_task: Option<gpui_kit::Task<()>>,
    find_scroll: bool,
    /// The field that heads the menu of the model while that menu is open (`model_search`): where the words of a script's `type` go
    /// when the keyboard is in it. Only a pointer: the field goes with its menu.
    model_search: Option<WeakEntity<Field>>,
    prefill_seq: u64,
    /// The prediction of the agent that the person put away (Escape, or a first letter typed): the `seq` of what `ChatLog::suggestion` held then. One that is newer shows again.
    suggestion_away: u64,
    /// The last link that the log told to open (`ChatLog::open_url`) that this window has opened or has found already told when it began.
    link_seq: u64,
    /// The look again at the files that the words and the chips of the Thread name, when the folder that holds them has not answered in time (`late_links`): the wait for it, and how many times it was made in a row.
    link_wake: Option<gpui_kit::Task<()>>,
    link_tries: u32,
    /// How many things the folders of the Thread's links had said late when the last frame was over: when it is more now, the Thread is drawn again to show them.
    links_heard: u64,
    /// The ear on the folders that the Thread's links depend on, which draws the Thread when one says something late, however long after the clock has stopped looking (`late_links`).
    link_ears: late_links::Ears,
    pub(crate) draft_task: Option<gpui_kit::Task<()>>,
    draft_keys: Vec<String>,
    draft_owner: draft_owner::Book,
    /// The draft of this Thread was written whole, with the messages that wait in its queue in front, for the form switch that is about to let it go (`keep_waiting_for_switch`): what the Thread saves of its
    /// own field is not written over it, until the switch is over (`let_go_of_kept_waiting` where it was not made).
    draft_kept_for_switch: bool,
    /// What the pane's book of sent messages keeps in its file, and what was looked at of it (`unsent.rs`).
    unsent: unsent::Unsent,
    /// The one message of this Thread that waits for a moment the person chose, and what was looked at of its file (`later_send.rs`).
    at_time: later_send::Kept,
    draft_edited: bool,
    /// Waiting brief prelude to prepend once to the next user message sent after an arrow revert (`ChatEvent::RestartFrom { say: None }`).
    restart_prelude: Option<String>,
    /// Whether this view was just created by an in-place restart/switch and is waiting for the new `cursio acp` session to report `ready`.
    restarting: bool,
    /// What is known of the version of the agent's program for the line of a silent start (`look_for_known_bad`, `known_bad` of the card).
    silent_bad: SilentBad,
    /// A letter was typed from the words a moment ago and no frame has been drawn since, so the field that has the keyboard now is not yet the
    /// platform's input handler (`letter_on_words`); cleared by the next draw.
    letters_by_hand: bool,
    /// What was said while the agent was on its way up, waiting for `Hello { ready: true }` (see `held`): told to the engine in order when it comes.
    held: Vec<held::Held>,
    /// What was in the composer right before `revert_to_here` replaced it, so the new view's composer keeps `cmd-z` undo history.
    prior_draft: Option<String>,
    /// The words in the field when the first message of this Thread was pressed with a Worktree to be made (`isolation_takes`). The field keeps them while the Worktree is made or held and is the
    /// person's meanwhile: what it holds when the Thread goes on, if that is not these words, was written after the press (`written_since_press`).
    first_pressed: Option<String>,
    pub(super) render_summary: RenderSummary,
    /// What the bar under the field left behind its overflow when it was last drawn (see `slots`): the menu of the overflow lists that.
    behind: slots::Behind,
    /// What shape the card is (the one row or the stacked card) and what the bar measured for the next frame to decide it from (`field_row`).
    row: field_row::Kept,
    /// What the foot of the card remembers: the mode before the plan, and the branch of the Thread (`composer_row`).
    memory: composer_row::Memory,
    /// What was last asked of the port of the server that the chip over the field names, and what the answer was (`port_watch`).
    ports: port_watch::PortWatch,
    /// Whether the beat of a second is running (`keep_time`): it runs only while something is counted by it.
    clock: bool,
    _subscriptions: Vec<Subscription>,
    /// Where the reader last watched the end of this conversation, or last spoke: news at or after this item gets the `"New"` line.
    read_mark: Option<usize>,
    /// The buttons that plugins put in the footer of the field, as the window last told them (`set_plugin_actions`).
    plugin_actions: Vec<ComposerAction>,
    /// The lines that plugins put under the field, as the window last told them (`set_plugin_lines`, `plugin_line`).
    plugin_lines: Vec<PluginLine>,
    /// How to ask the window which file viewers of plugins offer to draw a file that a chip names (`set_viewer_source`, `viewer_lines`).
    viewer_source: Option<ViewerSource>,
    /// The lines that plugins add to the menus of words that a person chose, the asking that waits for a plugin, the card of what it made and the rewrite of the draft that can be taken back (`plugin_acts`).
    acts: plugin_acts::Acts,
    /// The end of the list, which glides while the reader follows it (see `glide`).
    glide: glide::State,
    /// The room under the end of the list while a turn is at work (see `rest`).
    rest: rest::State,
    /// Where the field stands while the Thread is empty, and the door of the agent in the row over it (see `newroom`).
    placing: newroom::Placing,
    dropped_queue_seq: u64,
    /// The strip at the side of the conversation, a view of its own so that a move of the pointer over it does not ask for the whole
    /// conversation again (see `history_rail`).
    rail: Entity<history_rail::HistoryRail>,
    /// The index of the person's messages, made again only when the list or the log changed (see `prompt_index`).
    prompt_cache: prompt_index::Cache,
    /// The walk from one message of the person to the next: the one a key went to last, and the glide of the list to it (see `prompt_walk`).
    walk: prompt_walk::Walk,
    /// Whether this window asked the agent to stop the turn that runs (`stop`): the button at the right end of the bar is `Stopping` (its
    /// square quieter) and does not ask again until the turn is over. Another window's or the key's stop is told by the agent (`stopping`).
    stop_asked: bool,
    /// How many messages of the person had had their turn when that Stop was said: the Stop is of that turn only (`stop_stands`), so that a turn that began after it, which a Thread told again
    /// after a break of the link may show with no frame between, is not shown as stopped.
    stop_turn: usize,
    /// Since when the Stop that this window asked for has stood (`view_draft::StopWait`), read only while `stop_asked` is true: a stop that the agent
    /// has not heard for `STOP_WAIT` is said in the live line, and the button is Force stop.
    stop_wait: view_draft::StopWait,
    /// How many times a Stop was asked in this Thread, whether a turn was running or not (`stop`): a Thread that goes on by itself at a limit's
    /// reset is held back by a Stop that came after the plan was made (`workspace::limit_go_on`).
    stops_pressed: u32,
    /// The failed turn that `Try again` said once (the row of its footer) and how many rows the conversation had then: the button stays drawn
    /// until the agent takes the message up, and a second press before that is the same press (`retry`).
    retry_said: Option<(usize, usize)>,
    /// The message of a stalled turn that `Stop and send again` stopped, until the stop is over and it was said once more (`view_stall`): a second press while it waits is the first one again, and a turn
    /// that ended well on its own is not said again.
    send_again: Option<view_stall::SendAgain>,
    /// The failed turn whose card over the field the person put away with its cross (the row of its footer and the words it ended with): the card stays away
    /// for that failure and is there again for the next one (`error_card`).
    error_dismissed: Option<(usize, String)>,
    /// The failed turn (the row of its footer and the words it ended with) whose `Sign in` was pressed: the person has gone to sign in, so the card offers `Try again` as well,
    /// which it did not before the press because it cannot pass until the sign-in is done (`failure_ways`).
    sign_in_asked: Option<(usize, String)>,
    login_recovery: sign_in_way::reconnect::Recovery,
    /// Whether this view draws the foot over its field, where the way out of a failed turn stands as a card (`foot`): the Thread does at every frame, and the card
    /// of a side lists rows only, so the way out of its failed turn stays on the line of the turn.
    draws_foot: std::cell::Cell<bool>,
    /// Why the Thread could not be drawn, while it cannot: a panic of the frame or of a row was caught (`undrawable`), and the card with Reload
    /// and Open in Terminal stands where the list and the field were until Reload draws it again. None while it draws.
    undrawn: Option<undrawable::Undrawn>,
    /// Whether the view has drawn a whole frame at least once (`undrawable`): a Thread that never did has no picture to keep when its pane is switched.
    drawn: bool,
    /// Whether the view is kept only to be looked at (`still`): the last frame of a Thread whose pane was switched, under the card of the form that opens.
    still: bool,
    /// How wide the list last drew a note, in points (0 until it has drawn one): what the cut of a note's line is measured against (`notes`).
    note_room: std::rc::Rc<std::cell::Cell<f32>>,
    /// Whether the thoughts of the agent have rows (the switch `Show thinking` of the settings: `view_thoughts`).
    thought_rows: Thoughts,
    /// How the work of a turn is set in the rows (the choice `Calls in a Thread` of the settings: `view_calls`).
    calls: Calls,
    /// Where a web link of the Thread goes (the setting `Web links`): the Thread reads it when it is made, and the window gives it when the setting moves (`view_links`).
    web_links: crate::config::WebLinks,
    /// Which key sends and what it does while the agent works (the rows `Send a message with` and `While the agent works` of the settings: `send_ways`).
    send_choice: send_ways::Choice,
    /// What `Send now` on a message that waits does while the agent works (the row `Send now on a waiting message` of the settings: `send_ways::queue_send_input`).
    queue_send: crate::config::QueueSendNow,
    /// How wide the column is and whether long lines wrap, as the Thread last laid its rows out (the rows `Thread width` and `Wrap long lines` of the settings: `column`).
    column_look: (crate::config::ThreadWidth, bool),
    /// The step of the size of the agent's words in this Thread (`thread_text`: what the file says when the Thread is made, and what the settings say after that, `set_thread_text`).
    text_step: crate::config::ThreadText,
    /// Which calls have rows (the row `Hide calls` of the settings: `hidden_calls`).
    hide_calls: HideCalls,
    /// How many of the first items were told again from a session's history (`ChatLog::history`) when `slots` were set: the turns in them are
    /// over with no footer, and a Thread that is told that later (`Event::Resumed` comes after the items) sets all its slots again.
    history: usize,
    /// Whether a block whose language is `visual` is drawn as a page (the switch `Draw visuals in replies` of the settings: what the file says when the Thread is made, and what the settings say
    /// after that, `set_draws_visuals`).
    draws_visuals: bool,
    /// Whether the empty field offers the grey prediction of the next message (the switch `Suggest next message` of the settings: what the file says when the Thread is made, and what the settings
    /// say after that, `set_suggest_next`).
    suggest_next: bool,
    /// Whether the card of the message that is being answered sticks to the top of the list, and whether the drawer of the to-dos does (the switches `Pin the message at the top` and `Pin the to-dos at
    /// the top` of the settings: what the file says when the Thread is made, and what the settings say after that, `set_sticky_cards`).
    sticky_prompt: bool,
    sticky_todos: bool,
    /// The windows that the agent's calls of computer use brought pictures of, as the small card at the top of the Thread shows them (`computer_card.rs`).
    computer_card: computer_card::Card,
    /// Whether the pointer is on the card, which shows its close button (`computer_card::pointer_on_card` keeps it).
    computer_card_hot: bool,
    /// The time that the window was last asked to be drawn again for, and the wait for it: the card draws a frame only for half a minute, and nothing else need move at the end of it.
    computer_card_wake: Option<(Instant, gpui_kit::Task<()>)>,
    /// Whether the card is drawn at all (the switch `Show the windows the agent looks at` of the settings: what the file says when the Thread is made, and what the settings say after that,
    /// `set_computer_card`). The pictures are taken in either way, so that a card that is switched on in the middle of a turn shows what the agent has looked at in the last half minute.
    computer_card_on: bool,
    /// The spell check of the field (the switch `Check spelling while typing` of the settings: what the file says when the Thread is made, and what the settings say after that,
    /// `set_spell_check`), and what the system said of the words that are in the field.
    spell: view_spell::Spell,
    /// The quiet line of tips under the field of the empty Thread (the switch `Show tips in a new Thread` of the settings: what the file says when the Thread is made, and what the settings
    /// say after that, `set_show_tips`), and what it keeps of its change from one tip to the next (`tips`).
    tips: tips::Tips,
    /// The models that were starred for each agent the Thread has met (`model_stars`): what the config says when the Thread is made, and what the
    /// window says after that (`set_model_stars`).
    stars: model_stars::Book,
    /// The models that the lists of models leave out for each agent (`model_hidden`, `[model_hidden]`): what the config says when the Thread is made, and what the window says after that
    /// (`set_model_hidden`).
    hidden: std::collections::BTreeMap<String, Vec<String>>,
    /// What a new Thread of each agent starts with (`[agent_start.KEY]`): what the config says when the Thread is made, and what the window says after that (`set_agent_starts`). The foot of another agent's
    /// tab in the first menu shows the effort that this says (`model_menu::next_foot`).
    starts: std::collections::BTreeMap<String, crate::config::AgentStart>,
    /// The field of glyphs behind the room of the empty Thread: what it has heard, when it came on the screen, the task that wakes it and what its
    /// layer keeps from one frame to the next (see `glyph_field`).
    glyphs: glyph_field::rhythm::Glyphs,
    /// The corners of the card that this Thread's pane is, in points: round at all four on a card, and on a sheet only at the corners that are the sheet's. The window says them in every frame that it
    /// draws the pane (`set_card_radii`); the ground and the pictures behind the room take them over the card (`backdrops`).
    card_radii: crate::design::continuous::Radii,
    /// How far under the top of the Thread the pane's head reaches while it lies over the Thread's first rows (`set_head_clear`): the bar of the find begins under it. Nothing while the head has a
    /// room of its own.
    head_clear: f32,
    /// The line after the last row that says what the agent does now, and the room that it keeps (see `live_line`).
    live: live_line::Live,
    /// The message that a search of the words took this Thread to, and its light (see `view_hit`).
    seek: view_hit::Seek,
    /// A question asked beside this Thread: how the window starts it, and its card while it is open (see `side`).
    side: side::Slot,
    /// The card of a side question of omp while it is open (see `btw_panel`).
    btw: btw_panel::Slot,
    /// The reviews of this Thread's turns by other agents: how the window lists the agents that are ready, and what was asked (see `reviewer`).
    reviewer: reviewer::Slot,
    /// How many times the rows were replaced whole (`ChatLog::swaps`) when the list was last built: a log that has more has its list made
    /// again from the top (`view_swap`).
    swaps: u64,
    /// When this view first saw the rows of a preview, which stand until the agent is up: the quiet way back to the Terminal is offered from
    /// `OFFERS_BACK_AFTER` on, as the card of a start offers it (`view_swap`).
    previewed: Option<Instant>,
    /// When each message came, as this window saw it come, and what the pointer rests on (see `when`).
    moments: when::Moments,
    /// The small menu of a link or of a picture, while one is open (`small_menu`).
    small_menu: Option<small_menu::Shown>,
    /// The texts that name the Thread's folder, which the rows of its calls say a file from (`chat::folder_forms`, b777). They are read from the disk
    /// once for a folder, when the folder is set (`folder_forms_sync`), and a row asks them with a few comparisons of text.
    folder_forms: std::rc::Rc<chat::folder_forms::Forms>,
    /// What `folder_forms` was made for: the words the engine said for the folder, and the folder of the pane.
    folder_forms_for: (String, Option<PathBuf>),
    /// How many notes of the window's own were taken off the end of the Thread since the list was last built (a run of changes of a setting that came
    /// back to where it began, `ChatLog::note_setting`): the list takes them back as it takes back a message that waited, and shuts nothing that was open.
    retracted: usize,
    /// Where the boxes that scroll their own lines are scrolled to, and where the wheel goes over them (see `nested_scroll`).
    nested: nested_scroll::Boxes,
    /// Whether the list has just come back from what hid it (the wait for a saved session) and how far its arrival is (`quiet_start::ListFade`).
    list_fade: crate::quiet_start::ListFade,
    /// The message whose column the pointer is on, for the buttons under an answer that fade in with it (`cards::Pointed`, F14): told by the clear layer over the
    /// column (`cards::pointer_here`) and compared with the pointer at every frame, so a row that was rebuilt while the pointer was on it is never left lit.
    strip_hover: Option<usize>,
    /// The bar over the selected words of the field, and what it follows from one frame to the next (`view_format.rs`).
    format: view_format::FormatBar,
    /// How the draft is drawn, and the reading of its words that the field was last given (`view_styled.rs`).
    draft_look: view_styled::DraftLook,
    /// The handle that the card of the queue holds the keyboard with while a person walks the lines that wait with the arrows (`view_strips::queue_walk`). It is no tab stop: the keyboard comes to
    /// it by Up in the field and leaves by Down past the last line or by Escape, and nothing else gives it focus.
    queue_focus: FocusHandle,
    /// The line of the queue that the keyboard is on, by its words and its row, while it walks them; none while it is anywhere else (`view_strips::queue_walk`).
    queue_walk: Option<view_strips::queue_walk::On>,
    /// What the chips inside the words of the field keep from one frame to the next (`view_chips.rs`).
    field_chips: view_chips::FieldChips,
    /// The table that is open in the sheet over the Thread, when one is (`table_big`, b3264).
    table_big: Option<table_big::TableBig>,
    /// The report of the context that is open in the sheet over the Thread, when one is (`context_report`).
    report: Option<context_report::ContextReport>,
    /// The web address that a press on a link of the Thread asked about and that waits for its answer (`link_ask`, b3266).
    link_ask: Option<link_ask::LinkAsk>,
    /// The chips that were taken off the field, the last one last, each with the place it stood in and the paths of the chips that were left, while nothing else about the draft has
    /// changed (no letter, no other chip put on, no message sent): Undo puts them back one at a time, the last first (`put_back_chip`). Never more than the row can hold.
    detached: Vec<(usize, Attached, Vec<String>)>,
    /// The long paste that is the last thing done to the draft, while it is: Undo takes its chip away (`paste_chip::Pasted`, `take_pasted_chip`).
    pasted: Option<paste_chip::Pasted>,
    /// The long paste whose chip Undo took away, with the chip, until something else is done to the draft: Redo puts the chip back (`put_pasted_chip_back`).
    taken_paste: Option<(paste_chip::Pasted, Attached)>,
    /// The files that are open in the window, as the window last said (`set_open_files`): the `@` list names them first.
    open_files: Vec<PathBuf>,
    /// What the Thread knows of the file that keeps where it is read for the next window (`reading_place::Filing`).
    filing: reading_place::Filing,
    /// The wait for the list to be still, before the pictures that the last frame did not draw are given back (`picture_watch`).
    picture_watch: picture_watch::PictureWatch,
    /// Where the pictures that are on their way go in the words of the field (`placing.rs`).
    picture_places: placing::Placing,
}

/// Cached conversation-wide summaries keyed by `ChatLog::told` so per-frame `render` does not scan all items.
#[derive(Clone, Default)]
pub(super) struct RenderSummary {
    pub told: u64,
    pub len: usize,
    pub last_footer: Option<usize>,
    /// The plan of the turn that goes on (`ChatLog::plan_at_work`): the one card that is open for its steps. A plan of a turn that has ended is none.
    pub last_plan: Option<usize>,
    pub running_subagents: usize,
    pub localhost_url: Option<(String, String)>,
    pub derived_suggestions: (Vec<String>, Option<FailedRun>),
    pub queued_rows: Vec<(usize, String, Vec<String>)>,
    pub open_ask: Option<(usize, chat::Ask)>,
    prefix_cut: usize,
    prefix_localhost_url: Option<(String, String)>,
    /// The rows it was made of (`Rows::mark`): what was made of the rows before the turn is kept only while they are the ones it was made of.
    mark: Option<chat::RowsMark>,
    /// Whether the helpers at work were counted (they are, while the agent works): a summary made at rest has not counted the calls of the turns before, and a count of the turn alone is not
    /// the count of the Thread.
    counted_running: bool,
    /// Whether the turn that goes on had calls when this was made (or was not looked at): what the field offers of the calls is made again while it has.
    tail_calls: bool,
}

impl RenderSummary {
    fn compute(log: &chat::ChatLog, tree: &chat_tools::Tree) -> Self {
        let last_footer = log.items.iter().rposition(|item| matches!(item, Item::Footer { .. }));
        let last_plan = log.plan_at_work();
        let running_subagents = if log.working.is_some() { tree.running(&log.items) } else { 0 };
        let localhost_url = cursor::session_localhost_url(&log.items);
        let derived_suggestions = derive_suggestions(log);
        let mut queued_rows = Vec::new();
        for item in &log.items {
            if let Item::User { text, queued: true, files } = item {
                queued_rows.push((queued_rows.len(), text.clone(), files.clone()));
            }
        }
        let open_ask = log.items.iter().enumerate().rev().find_map(|(ix, item)| match item {
            Item::Ask(ask) if ask.answer.is_none() => Some((ix, Ask::clone(ask))),
            _ => None,
        });
        Self {
            told: log.told,
            len: log.items.len(),
            last_footer,
            last_plan,
            running_subagents,
            localhost_url,
            derived_suggestions,
            queued_rows,
            open_ask,
            prefix_cut: 0,
            prefix_localhost_url: None,
            mark: Some(log.items.mark()),
            counted_running: log.working.is_some(),
            tail_calls: true,
        }
    }

    /// What a Thread that grows by a piece of the turn that goes on makes of it: the rows before the turn are as they were (the summary is made over only what came after them) as
    /// long as nothing was changed among them (`Rows::first_changed_since`), and the turn is words, thoughts and calls with none of the cards that its end or a question adds.
    fn compute_from(log: &chat::ChatLog, tree: &chat_tools::Tree, turn_cut: usize, prev: &Self) -> Self {
        if turn_cut == 0 || prev.len < turn_cut || log.items.len() < turn_cut {
            return Self::compute(log, tree);
        }
        if !prev.mark.is_some_and(|mark| log.items.first_changed_since(mark) >= turn_cut) {
            return Self::compute(log, tree);
        }
        let tail = &log.items[turn_cut..];
        let simple_tail = tail.iter().all(|item| matches!(item, Item::User { queued: false, .. } | Item::Said(_) | Item::Thought(_) | Item::Tool(_)));
        if !simple_tail || !prev.queued_rows.is_empty() || prev.open_ask.is_some() || prev.running_subagents > 0 || prev.counted_running != log.working.is_some() {
            return Self::compute(log, tree);
        }
        let (prefix_localhost_url, last_footer, last_plan) = if prev.prefix_cut == turn_cut {
            (prev.prefix_localhost_url.clone(), prev.last_footer, prev.last_plan)
        } else {
            let prefix = &log.items[..turn_cut];
            (
                cursor::session_localhost_url(prefix),
                prefix.iter().rposition(|item| matches!(item, Item::Footer { .. })),
                chat::plan_at_work_in(prefix, log.history),
            )
        };
        let localhost_url = cursor::session_localhost_url(tail).or_else(|| prefix_localhost_url.clone());
        // A call of the turn can name a file, or end badly, and so changes what the field offers; words and thoughts do not.
        let has_calls = tail.iter().any(|item| matches!(item, Item::Tool(_)));
        Self {
            told: log.told,
            len: log.items.len(),
            last_footer,
            last_plan,
            running_subagents: if log.working.is_some() { tree.running_from(&log.items, turn_cut) } else { 0 },
            localhost_url,
            derived_suggestions: if has_calls || prev.tail_calls { derive_suggestions(log) } else { prev.derived_suggestions.clone() },
            queued_rows: Vec::new(),
            open_ask: None,
            prefix_cut: turn_cut,
            prefix_localhost_url,
            mark: Some(log.items.mark()),
            counted_running: log.working.is_some(),
            tail_calls: has_calls,
        }
    }
}

/// What putting the files back would change, as far as git has said, for the question under a message (see `ChatView::begin_revert`).
#[derive(Clone, Debug, PartialEq)]
enum Preview {
    /// Git is being asked.
    Reading,
    /// The files that would change, each with the lines that would be put in and taken out.
    Ready(Vec<(String, usize, usize)>),
    /// Git could not say, and why.
    Failed(String),
}

/// What the question about the files goes on to do once it is answered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Then {
    /// The arrow back under the message: the conversation goes back to it, and its words are in the field.
    Revert,
    /// The edit box (`edit_box`): the conversation is cut before the message, and what was written in the box is said as the next one.
    Send,
}

/// The question that is asked under the message at `ix` before the conversation is taken back to it (`id` tells it from the ones before).
struct RevertAsk {
    ix: usize,
    id: u64,
    preview: Preview,
    /// What is done when it is answered: the bar has two buttons for the arrow and three for the box.
    then: Then,
}

/// The right-click / `ContextMenu` popup of a message in the conversation (`msg-menu`).
struct MsgMenu {
    at: (f32, f32),
    popup: Entity<PopupMenu>,
    /// The menu was opened by the keyboard and has no line lit yet: its first is lit once the menu is drawn (`ChatView::msg_menu_layer`). A menu that the pointer opened has none lit until the pointer is over one.
    light_first: std::cell::Cell<bool>,
    _let_go: Subscription,
}

/// His message that is open as the box that edits it (`edit_box`), one at a time. The words are in a text area of their own: the field
/// under the conversation keeps its draft.
struct Edit {
    /// The item that is edited: his message.
    ix: usize,
    field: Entity<TextareaState>,
    /// The files that go along with it: the message's own, less the ones that were taken off.
    files: Vec<String>,
    /// Whether the keyboard was in the words when the window was last drawn (`render` asks): the ring round the box is drawn then.
    keyed: bool,
    /// What the box listens to in its text area: Return sends, and each change draws it again at the height of its words.
    _listening: Subscription,
}

#[cfg(test)]
fn sync_stamps(stamps: &mut HashMap<usize, SystemTime>, items: &[Item], now: SystemTime) {
    sync_stamps_from(stamps, items, 0, now);
}

fn sync_stamps_from(stamps: &mut HashMap<usize, SystemTime>, items: &[Item], from: usize, now: SystemTime) {
    // What is stamped is what was sent, the end of a turn and, since b2066, the note of a compaction that was done, whose divider says when (`notes::wears_a_time`).
    if from == 0 {
        stamps.retain(|&at, _| items.get(at).is_some_and(notes::wears_a_time));
    } else {
        stamps.retain(|&at, _| at < from || items.get(at).is_some_and(notes::wears_a_time));
    }
    let start = from.min(items.len());
    for (offset, item) in items[start..].iter().enumerate() {
        let at = start + offset;
        if notes::wears_a_time(item) {
            stamps.entry(at).or_insert(now);
        }
    }
}

#[cfg(test)]
std::thread_local! {
    static TEST_CHAT_TOOLS: std::cell::Cell<Option<(crate::config::ChatTools, crate::config::ChatTools)>> =
        const { std::cell::Cell::new(None) };
}

#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn with_test_chat_tools<R>(
    level: crate::config::ChatTools,
    plain: crate::config::ChatTools,
    f: impl FnOnce() -> R,
) -> R {
    struct Guard(Option<(crate::config::ChatTools, crate::config::ChatTools)>);
    impl Drop for Guard {
        fn drop(&mut self) {
            TEST_CHAT_TOOLS.with(|slot| slot.set(self.0));
        }
    }
    let prev = TEST_CHAT_TOOLS.with(|slot| slot.replace(Some((level, plain))));
    let _guard = Guard(prev);
    f()
}

#[cfg(test)]
std::thread_local! {
    static TEST_CALLS: std::cell::Cell<Option<Calls>> = const { std::cell::Cell::new(None) };
}

/// `f` with every Thread that it makes set as `calls` says, in place of what a test's config says (`Config::thread_calls`: `every`, so that what the older
/// tests pin about the rows of a call is still pinned), and as it was after it.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn with_test_calls<R>(calls: Calls, f: impl FnOnce() -> R) -> R {
    struct Guard(Option<Calls>);
    impl Drop for Guard {
        fn drop(&mut self) {
            TEST_CALLS.with(|slot| slot.set(self.0));
        }
    }
    let prev = TEST_CALLS.with(|slot| slot.replace(Some(calls)));
    let _guard = Guard(prev);
    f()
}

#[cfg(test)]
std::thread_local! {
    static TEST_CONFIG: std::cell::RefCell<Option<crate::config::Config>> = const { std::cell::RefCell::new(None) };
}

/// `f` with every Thread that it makes reading `config` as the file of the person (`config_of_the_thread`), in place of the defaults that a test's Thread has, and as it was after it:
/// a Thread that is made under a choice (`Hide calls`, `Show thinking`) is not one that is told it afterwards, and a test of the window tells the two roads apart.
#[cfg(all(test, feature = "offscreen"))]
pub(crate) fn with_test_config<R>(config: crate::config::Config, f: impl FnOnce() -> R) -> R {
    struct Guard(Option<crate::config::Config>);
    impl Drop for Guard {
        fn drop(&mut self) {
            TEST_CONFIG.with(|slot| *slot.borrow_mut() = self.0.take());
        }
    }
    let prev = TEST_CONFIG.with(|slot| slot.borrow_mut().replace(config));
    let _guard = Guard(prev);
    f()
}

/// How the work of a turn is set in a Thread when it is made: what the file says (or what a window that a script drives has), and what the settings say
/// after that (`set_calls`).
fn calls_of_the_thread() -> Calls {
    #[cfg(test)]
    {
        if let Some(calls) = TEST_CALLS.with(|slot| slot.get()) {
            return calls;
        }
    }
    config_of_the_thread().thread_calls()
}

/// The config as a Thread reads it when it is made: the owner's file in the app and the defaults in a test (or what `with_test_config` says), where his `chat_tools` or
/// his `checkpoints` would otherwise decide what a window draws. It is the one place of this file that loads the config (a test audits that).
fn config_of_the_thread() -> crate::config::Config {
    #[cfg(test)]
    {
        TEST_CONFIG.with(|slot| slot.borrow().clone()).unwrap_or_default()
    }
    #[cfg(not(test))]
    {
        crate::config::Config::load().0
    }
}

/// What a Thread has in tools when it is made, as the level and in words, and what a plain Thread has in words: the level that holds in its `folder` (a project may
/// say its own, never above the general one), where it is a folder of this Mac, and, where the person set one on the page of the agent `who`, that agent's own level
/// (`View::tools_for`: the rule of the project still caps it, and the master switch turns every level off).
fn initial_chat_tools(folder: Option<&Path>, who: &str) -> (crate::config::ChatTools, Option<String>, Option<String>) {
    let agent = crate::vendors::by_name(who);
    let at = |cfg: &crate::config::Config| match folder {
        Some(folder) => cfg.for_folder(folder).tools_for(cfg, agent),
        None => cfg.general_view().tools_for(cfg, agent),
    };
    #[cfg(test)]
    let (level, plain) = TEST_CHAT_TOOLS.with(|slot| slot.get()).unwrap_or_else(|| {
        let cfg = config_of_the_thread();
        (at(&cfg), crate::config::ChatTools::of(cfg.tools.set))
    });
    #[cfg(not(test))]
    let (level, plain) = {
        let cfg = config_of_the_thread();
        (at(&cfg), crate::config::ChatTools::of(cfg.tools.set))
    };
    (level, cursor::tools_words(level), cursor::tools_words(plain))
}

impl ChatView {
    pub(crate) fn discard_switch_prelude(&mut self) {
        self.restart_prelude = None;
    }

    pub fn new(terminal: Entity<Terminal>, theme: Theme, mono: SharedString, local: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let composer = cx.new(|cx| {
            TextareaState::new(window, cx)
                .scroll_bounce(false)
                .auto_grow(field::REST_ROWS, field::MAX_ROWS)
                .submit_on_enter(true)
                .placeholder(tr!("Ask anything"))
        });
        let focus = gpui_kit::Focusable::focus_handle(&composer, cx);
        // A long conversation is built from its last rows on: the way to the rest is the first row (see `chat_msgs::first_from`).
        let from = terminal.read(cx).chat().map_or(0, |log| chat_msgs::first_from(&log.items));
        // The heads of a Thread that has had more than one agent are the same whether this window saw them come or was made over the whole of them
        // (a reload, a restart, a switch that carried the rows): one rule, `heads::of`.
        let heads = terminal.read(cx).chat().map(heads::of).unwrap_or_default();
        let who = terminal.read(cx).chat().map(|log| log.who.clone()).unwrap_or_default();
        let tree = terminal.read(cx).chat().map(|log| log.tree()).unwrap_or_default();
        // Whether its thoughts have rows is what the file says when the Thread is made, and what the settings say after that.
        let thought_rows = Thoughts::of(config_of_the_thread().show_thoughts());
        let calls = calls_of_the_thread();
        let hide_calls = config_of_the_thread().hide_calls();
        // Its tools are the level of the folder it is in (a Thread on another computer is in no folder of this Mac).
        let folder = if local { terminal.read(cx).cwd.clone() } else { None };
        let (tools_level, tools, plain_tools) = initial_chat_tools(folder.as_deref(), &who);
        let history = terminal.read(cx).chat().map_or(0, |log| log.history);
        // A Thread that is made over a conversation that has spoken calls in it has their words behind the lines that stand for them from the first frame (`call_fold.rs`): only a call that ended has such a line yet.
        let talk = terminal.read(cx).chat().map(|log| log.call_talk(None, &[])).unwrap_or_default();
        let slots = terminal.read(cx).chat().map(|log| slots_hiding_talk(hide_calls, thought_rows, calls, history, &log.items, &heads, &tree, &talk, 0, &[], None)).unwrap_or_default();
        let sigs = terminal.read(cx).chat().map(|log| signatures_from_with_tree(log, &slots, from, &tree)).unwrap_or_default();
        let render_summary = terminal.read(cx).chat().map(|log| RenderSummary::compute(log, &tree)).unwrap_or_default();
        let said_blocks = SaidCache::default();
        let rows = terminal
            .read(cx)
            .chat()
            .map(|log| build_rows_range(log, &slots, &sigs, from, from..log.items.len(), render_summary.last_footer, &said_blocks))
            .unwrap_or_default();
        let list_count = rows.len() + usize::from(from > 0);
        let list = cx.new(|cx| MessageScrollerState::new(list_count, cx));
        let mut took = HashMap::new();
        if let Some(log) = terminal.read(cx).chat().filter(|log| log.working.is_some()) {
            note_times(&mut took, &log.items);
        }
        // A helper that is at work when the window takes the Thread up is counted quiet from now: it was not seen to speak before.
        let mut helper_spoke = HashMap::new();
        if let Some(log) = terminal.read(cx).chat() {
            subagent_card::note_words(&mut helper_spoke, &log.items, &tree, &took, Instant::now());
        }
        let waiting = terminal.read(cx).chat().map_or(0, waiting_at_end);
        let told = terminal.read(cx).chat().map_or(0, |log| log.told);
        let states = cx.new(|cx| States::new(terminal.clone(), look_of(theme), mono.clone(), local, cx));
        let find_field = cx.new(|cx| Field::new(tr!("Find in this Thread"), theme, 13.0, window, cx));
        let (ask, ask_typing) = ask_dock::AskState::new(theme, window, cx);
        let told_at_first = terminal.read(cx).chat().map_or(0, |log| log.told);
        let swaps_at_first = terminal.read(cx).chat().map_or(0, |log| log.swaps);
        // A Thread that is made over rows that stand as a preview counts the wait for the way back from now.
        let previewed_at_first = terminal.read(cx).chat().is_some_and(|log| log.previewing() && !log.over).then(widgets::now);
        // What is in the Thread when the view begins came when nobody here was looking: it has no time (see `when`).
        let moments_at_first = when::Moments::begin(terminal.read(cx).chat().map_or(0, |log| log.items.len()));
        let read_mark = terminal
            .read(cx)
            .chat()
            .filter(|log| log.ready || !log.items.is_empty())
            .map(|log| log.items.len());
        let composing = std::rc::Rc::new(std::cell::Cell::new(false));
        let subscriptions = vec![
            ask_typing,
            cx.subscribe(&states, |this, _, way: &Way, cx| {
                let event = match way {
                    Way::Terminal => ChatEvent::OpenTerminal,
                    Way::Resume(session) => ChatEvent::ResumeThread(session.clone()),
                    Way::Fork(session) => ChatEvent::ForkThread(session.clone()),
                    Way::Carry(summary) => ChatEvent::CarryOn(summary.clone()),
                    Way::TypeInstall(line) => ChatEvent::InstallInTerminal(line.clone()),
                    // The pane's agent is begun again as a new Thread (`/new`'s way), and the Agents page of Settings is the last line of the list of agents (`agent_list::ADD_AGENT`).
                    Way::NewThread => ChatEvent::NewChat,
                    Way::OpenAgents => ChatEvent::PickAgent { id: agent_list::ADD_AGENT.to_string(), alt: false },
                    // The pane is closed as its own x closes it, asking first where something is at work in it (`Workspace::request_close_pane`).
                    Way::CloseTab => ChatEvent::CloseThread,
                    // The page of Node.js opens where a link of the Thread does, in the browser that the setting `Web links` names, and the window is told nothing.
                    Way::OpenNodePage => return this.open_link(crate::welcome::plan::NODE_GET_IT, cx),
                    // The wait of a session that opens is given up as the line of a new Thread's start gives its wait up: the engine ends it and the card of a Thread that did not open stands in the page's place.
                    Way::StopWaiting => {
                        this.tell(&crate::chat::Input::StopWaiting, cx);
                        return;
                    }
                    Way::GetHelp => ChatEvent::GetHelp,
                };
                cx.emit(event);
            }),
            // What is typed in the bar of Command-F is looked for as it is typed.
            cx.subscribe(&find_field, |this, _, _: &FieldEvent, cx| this.find_changed(cx)),
            cx.subscribe_in(&composer, window, |this, _, event: &InputEvent, window, cx| match event {
                // Return sends; Shift and Return begin another line.
                // Command and Return is the other way while the agent works (`send_ways`): it steers where the agent takes a message into a turn.
                // Where the settings say that Command and Return sends, Return begins a line instead (`entered`).
                InputEvent::PressEnter { shift: false, secondary } => {
                    this.entered(if *secondary { send_ways::SendKey::Command } else { send_ways::SendKey::Plain }, window, cx)
                }
                InputEvent::Change => {
                    crate::diary::edit_reached();
                    this.code.forget();
                    this.composer_changed(window, cx);
                }
                InputEvent::Focus => cx.emit(ChatEvent::Focused),
                InputEvent::Blur => {
                    this.composer_let_go(window, cx);
                    this.draft_save_now(cx)
                }
                _ => {}
            }),
            // What the program tells, and what the pane does, change what is shown.
            cx.observe_in(&terminal, window, |this, _, window, cx| {
                this.sync(cx);
                #[cfg(test)]
                let _in = crate::testkit::alloc::phase(crate::testkit::alloc::Phase::Follows);
                this.note_preview(cx);
                this.come_back_now(cx);
                this.find_refresh(cx);
                this.hit_seek(cx);
                this.draft_restore(window, cx);
                this.address(window, cx);
                this.ask_sync(window, cx);
                this.auto_allow(cx);
                this.handoff_refresh(cx);
                this.model_sheet_follows(cx);
                this.tree_sheet_follows(cx);
                this.login_sheet_follows(cx);
                this.logout_sheet_follows(cx);
                this.info_sheet_follows(cx);
                this.keep_time(cx);
                this.approval_follows(cx);
                this.send_again_follows(cx);
                cx.notify();
            }),
            cx.on_app_quit(|this, cx| {
                this.draft_save_now(cx);
                this.sends_save_now(cx);
                this.keep_place_now(cx);
                async {}
            }),
            // Where the Thread is read is kept for the next window once the list has said that it moved and been still (`place_moved`); the quit above keeps it too.
            cx.observe(&list, |this, _, cx| this.place_moved(cx)),
            // Tab takes what the agent predicts that the person writes next (`suggest.rs`). It is asked for before the key bindings are, as the menu of the model asks for its Tab: the
            // window binds Tab to walk the keyboard on, a binding is used before a key-down listener, and no listener of ours would hear the key. A modifier makes it another key.
            {
                let this = cx.weak_entity();
                cx.intercept_keystrokes(move |event, window, cx| {
                    let key = &event.keystroke;
                    if key.key != "tab" || key.modifiers.modified() {
                        return;
                    }
                    // Words of a dictation that were kept for the person to put in come before a prediction: they are what the person said (`dictation_kept.rs`).
                    if this.update(cx, |view, cx| view.insert_kept_by_key(window, cx) || view.take_suggestion(window, cx)).unwrap_or(false) {
                        cx.stop_propagation();
                    }
                })
            },
            // Tab and Shift and Tab inside a block of code of the draft put its lines in and out (`view_code.rs`): asked for before the bindings, for the reason of the Tab above. A Tab
            // that comes right after Escape is not the block's: the keyboard walks on.
            {
                let this = cx.weak_entity();
                cx.intercept_keystrokes(move |event, window, cx| {
                    let key = &event.keystroke;
                    let m = key.modifiers;
                    let walks_on = this.update(cx, |view, _| view.code.saw(&key.key, view.focus.is_focused(window))).unwrap_or(false);
                    if walks_on || key.key != "tab" || m.control || m.platform || m.alt || m.function {
                        return;
                    }
                    if this.update(cx, |view, cx| view.code_tab(m.shift, window, cx)).unwrap_or(false) {
                        cx.stop_propagation();
                    }
                })
            },
            // The words that are selected in the field, and whether the keyboard is in it, are what the bar over them follows (`view_format.rs`).
            cx.observe_in(&composer, window, |this, _, window, cx| {
                this.dictation_follows(cx);
                this.format_follows(window, cx);
                this.composing_follows(window, cx);
                this.restyle(cx);
                this.code_follows(cx);
            }),
            // A composition that the system lets go of tells nobody (`unmarkText`): its letters are read as the change they are before the key that comes after is dealt with (`composer_settle`).
            {
                let (this, composing) = (cx.weak_entity(), composing.clone());
                cx.intercept_keystrokes(move |_, window, cx| {
                    if composing.get() {
                        this.update(cx, |view, cx| view.composer_settle(window, cx)).ok();
                    }
                })
            },
            // Option and a key that types a letter of the layout is the letter and not one of the Thread's keys (`field_keys::option_types_a_letter`): each press is told so before the keys are asked.
            cx.intercept_keystrokes(|event, _, _| field_keys::note_option_letter(&event.keystroke)),
            // A window that is covered or minimised is paced for nobody: the answer that is being written lets go of its pace (`reveal`).
            {
                let this = cx.weak_entity();
                window.observe_window_visibility(move |visibility, _, cx| {
                    this.update(cx, |this, cx| this.window_seen(visibility.is_visible(), cx)).ok();
                })
            },
            // The keyboard that was on a stop of a row of files that a frame does not draw (the chip `More` of a pane that was made wide, a thumbnail that a narrow pane leaves out) is given to the row's own place.
            cx.on_focus_lost(window, |this, window, cx| this.keyboard_lost_in_a_row(window, cx)),
        ];
        let spans = cursor::Seen::default();
        let rail = history_rail::HistoryRail::entity(&terminal, &spans, &list, cx.weak_entity(), theme, cx);
        let mut view = ChatView {
            terminal,
            theme,
            card_theme: LiveTheme::new(std::cell::Cell::new(theme)),
            come_back: None,
            come_back_by: Vec::new(),
            place_asked: false,
            mono,
            composer,
            focus,
            page: None,
            list,
            rows,
            said_blocks,
            reveal: reveal::Reveal::default(),
            sigs,
            waiting,
            slots,
            heads,
            who,
            took,
            helper_spoke,
            tree,
            unread: 0,
            told,
            flipped: HashSet::new(),
            open_rows_read: None,
            moves: RefCell::default(),
            queue_moves: RefCell::default(),
            queue_over: None,
            queue_pick: Default::default(),
            queue_split_ask: None,
            queue_refusal_seq: told_at_first,
            stops: RefCell::default(),
            folds: HashMap::new(),
            stamps: HashMap::new(),
            model_watch: model_change::Watch::default(),
            leaving: None,
            card_reply: None,
            compact: compact_offer::Memory::default(),
            branch_ways: branch_ways::Memory::default(),
            budget: budget_guard::Memory::of(config_of_the_thread().task_budget()),
            resume_source: None,
            started_source: None,
            assistants_source: None,
            addressee_source: None,
            space_source: None,
            room_dispatch: None,
            assistant_page: assistant_space::Shown::default(),
            standing_source: None,
            handover_words: None,
            handover_check: None,
            standing: standing_latch::Latch::default(),
            delegate: delegate::State::default(),
            evidence: evidence::State::default(),
            arrived: HashMap::new(),
            empty: true,
            composing,
            code: view_code::CodeCaret::default(),
            ring: (false, 0),
            morph: Morph::default(),
            says: String::new(),
            ask,
            files: Vec::new(),
            missing: draft_missing::Missing::default(),
            file_seen: RefCell::new(None),
            attach: attach_row::Kept::default(),
            peek: peek::Peek::default(),
            recall: Recall::default(),
            local,
            machine: None,
            this_mac: crate::sidebar::this_mac().to_string(),
            offering: None,
            passaging: None,
            passage_reads: 0,
            offers_read: std::cell::Cell::new(None),
            skill_text: skill_text::Pending::default(),
            omp_sheet: None,
            picker_sheet: None,
            refused_open: None,
            last_escape: None,
            share_escape: None,
            stash: None,
            edit_session: None,
            dictation: None,
            dictation_seat: None,
            dictation_kept: None,
            dictation_insertion: None,
            term_offer: None,
            term_asked: None,
            call: None,
            call_held: std::rc::Rc::new(std::cell::Cell::new(false)),
            call_field: None,
            call_focus_pending: false,
            call_details: false,
            call_transcript: false,
            call_gear: None,
            call_input: None,
            call_from: None,
            talk,
            call_shown: Vec::new(),
            last_typed: None,
            field_as_text: false,
            fold_refused: false,
            path_offers: Vec::new(),
            states,
            index: None,
            indexed_for: None,
            indexing_for: None,
            indexed_at: None,
            indexed_near_for: None,
            index_took: Duration::ZERO,
            found_files: RefCell::default(),
            found_folders: RefCell::default(),
            mentions: context::Mentions::default(),
            session_allowed_tools: HashSet::new(),
            govern: govern::State::default(),
            handoff: handoff_bar::State::default(),
            range: range_copy::State::default(),
            from,
            widened: false,
            copied: None,
            leaves: Default::default(),
            strips: RefCell::new(HashMap::new()),
            undo: None,
            undid: 0,
            hunk_states: HashMap::new(),
            kept_turns: HashMap::new(),
            revert_confirm: None,
            reverting: false,
            revert_ask: None,
            revert_asks: 0,
            editing: None,
            cite_edit: None,
            cite_from: None,
            work: work_block::Work::default(),
            returned: returned::Returned::new(),
            msg_menu: None,
            msg_menu_return_focus: None,
            edit_drafts: std::collections::BTreeMap::new(),
            pending_open_edit: None,
            suggested_files: Vec::new(),
            suggested_error: None,
            dismissed_suggestions: HashSet::new(),
            todos_open: false,
            tray_own_open: false,
            cancelled_subagents: HashSet::new(),
            subs: subagent_list::Hold::default(),
            family: family_bar::Roster::default(),
            cached_branch: None,
            tool_calls: tools_list::Tally::default(),
            tools,
            tools_level,
            plain_tools,
            pills: cursor::Pills::default(),
            spans,
            row_items: Default::default(),
            picked: None,
            selection_holds: false,
            his_pick: None,
            code_pick: None,
            read_aloud: None,
            pane_press: None,
            find: {
                let mut find = find::Find::default();
                find.set_budget(find::Budget::in_a_frame());
                find
            },
            find_field,
            find_told: told_at_first,
            find_task: None,
            find_scroll: false,
            model_search: None,
            prefill_seq: 0,
            suggestion_away: 0,
            link_seq: told_at_first,
            link_wake: None,
            link_tries: 0,
            links_heard: 0,
            link_ears: late_links::Ears::default(),
            draft_task: None,
            draft_keys: Vec::new(),
            draft_owner: draft_owner::Book::default(),
            draft_kept_for_switch: false,
            unsent: unsent::Unsent::default(),
            at_time: later_send::Kept::default(),
            draft_edited: false,
            restart_prelude: None,
            restarting: false,
            silent_bad: SilentBad::Unasked,
            letters_by_hand: false,
            held: Vec::new(),
            prior_draft: None,
            first_pressed: None,
            render_summary,
            behind: Default::default(),
            row: Default::default(),
            memory: Default::default(),
            ports: Default::default(),
            clock: false,
            _subscriptions: subscriptions,
            read_mark,
            plugin_actions: Vec::new(),
            plugin_lines: Vec::new(),
            viewer_source: None,
            acts: plugin_acts::Acts::default(),
            glide: glide::State::default(),
            rest: rest::State::default(),
            placing: newroom::Placing::default(),
            dropped_queue_seq: 0,
            rail,
            prompt_cache: Default::default(),
            walk: Default::default(),
            stop_asked: false,
            stop_turn: 0,
            stop_wait: Default::default(),
            stops_pressed: 0,
            retry_said: None,
            send_again: None,
            error_dismissed: None,
            sign_in_asked: None,
            login_recovery: Default::default(),
            draws_foot: std::cell::Cell::new(false),
            undrawn: None,
            drawn: false,
            still: false,
            note_room: Default::default(),
            thought_rows,
            calls,
            web_links: config_of_the_thread().terminal.web_links,
            send_choice: send_ways::Choice::of(&config_of_the_thread()),
            queue_send: config_of_the_thread().queue_send_now(),
            column_look: column::of_the_thread(),
            text_step: text_size::of_the_thread(),
            hide_calls,
            history,
            draws_visuals: config_of_the_thread().draw_visuals,
            suggest_next: config_of_the_thread().suggest_next(),
            sticky_prompt: config_of_the_thread().sticky_prompt(),
            sticky_todos: config_of_the_thread().sticky_todos(),
            computer_card: Default::default(),
            computer_card_hot: false,
            computer_card_wake: None,
            computer_card_on: config_of_the_thread().computer_card(),
            spell: view_spell::Spell::new(config_of_the_thread().spell_check()),
            tips: tips::Tips::of(config_of_the_thread().show_tips),
            stars: model_stars::Book::of(&config_of_the_thread().model_stars),
            hidden: config_of_the_thread().model_hidden.clone(),
            starts: config_of_the_thread().agent_start.clone(),
            glyphs: Default::default(),
            card_radii: crate::design::continuous::Radii::all(crate::design::Form::Card.corner().points()),
            head_clear: 0.0,
            live: Default::default(),
            seek: Default::default(),
            side: Default::default(),
            btw: Default::default(),
            reviewer: Default::default(),
            swaps: swaps_at_first,
            previewed: previewed_at_first,
            moments: moments_at_first,
            small_menu: None,
            folder_forms: Default::default(),
            folder_forms_for: Default::default(),
            retracted: 0,
            nested: Default::default(),
            list_fade: Default::default(),
            strip_hover: None,
            format: Default::default(),
            draft_look: Default::default(),
            queue_focus: cx.focus_handle(),
            queue_walk: None,
            field_chips: Default::default(),
            table_big: None,
            report: None,
            link_ask: None,
            detached: Vec::new(),
            pasted: None,
            taken_paste: None,
            open_files: Vec::new(),
            filing: Default::default(),
            picture_watch: Default::default(),
            picture_places: placing::Placing::new(window.window_handle()),
        };
        view.folder_forms_sync(cx);
        if let Some(log) = view.terminal.read(cx).chat() {
            let said: Vec<(String, Vec<String>)> = log
                .items
                .iter()
                .filter_map(|item| match item {
                    Item::User { text, files, queued: false } => Some((text.clone(), files.clone())),
                    _ => None,
                })
                .collect();
            for (text, files) in said {
                // A message that placed pictures in its words comes back with them in their places (`inline_media::back_to_draft`).
                let back = crate::inline_media::back_to_draft(&text, &files);
                view.recall.push(&back.text, &files);
                if !back.places.is_empty() {
                    view.recall.keep(&back.text, placing::chips_of(&back.places));
                }
            }
        }
        view.draft_restore(window, cx);
        view.follow_login(cx);
        // A local pane can finish a turn while no window is open. Its rows may already be here and no more news will come.
        // Settle the saved sends now, before another restart can bring back the same session without those rows.
        if local && view.readable_log(cx).is_some_and(|log| log.items.ended_users() > 0) {
            view.sends_follow(cx);
        }
        view.address(window, cx);
        view.keep_time(cx);
        // A Thread of omp that is already up when its window is made (a pane that comes back from omp's own screen) has no event to wait for: its approval is read now.
        view.approval_follows(cx);
        view.read_earlier_prompts(cx);
        view.forget_fields_when_let_go(window, cx);
        file_chip::forget_when_let_go(cx);
        picture_watch::forget_when_let_go(cx);
        screen_share::stop_when_let_go(cx);
        view
    }
}

#[cfg(test)]
mod tests;

// What a path with a drive or backslashes is in the words of a Thread (the object of a row, the files that the field offers, what a command says of itself, where `Always allow` is given for an edit).
#[cfg(test)]
mod windows_path_words_tests;

// The size that the code of a Thread is drawn at (`font.code_size`): the one it always was, and the lines of a command's well that are made of it.
#[cfg(test)]
mod code_size_tests;

// What a frame of a Thread reads of the window's own files is bounded: a state folder that does not answer holds the first frame for a blink and none after it.
#[cfg(test)]
mod bounded_presses_tests;

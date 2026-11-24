//! The fold at the end of the Agents page, `More`: everything that is not the list of agents. What agents are told at the start of a
//! session and how far they may go in starting agents of their own, Undo's checkpoints, whether a Thread shows its thinking, whether a
//! message you send rises to the top of it, the restart, an agent of your own, the programs that are followed and the ones the palette
//! starts. Nothing is gone from the page: it is behind one line that says what is in it, a search finds each row and opens the fold on the
//! hit (the group is `ADVANCED_AGENTS`, whose line a script presses as `settings-advanced-agents`), and a fold that holds something the
//! person set is open when the page is (`more_is_set` says when).

use super::*;
use crate::checkpoint::Limits;
use crate::config::{HideCalls, QueueSendNow, SendWhileWorking, SendWith, SwitchCarries, ThreadCalls, ThreadSleep, ThreadWidth};
use crate::config::project::{Key, View};
use crate::keymap::live::chord_or;

/// What the line of the fold says is in it, under its title.
pub(in crate::settings_ui) const MORE_ABOUT: &str = "What agents are told, Undo, thinking, restarts, agents of your own";

/// The rows of the page that are about a Thread and not about an agent: what is shown of its thinking, where a message you send goes, and the
/// restart. Each is spelled once, for the row and for the search.
pub(in crate::settings_ui) const SHOW_THINKING: &str = "Show thinking";
pub(in crate::settings_ui) const SHOW_THINKING_ABOUT: &str = "One line for each thought; press it to read the words. Off: they are not shown.";
pub(in crate::settings_ui) const SHOW_THINKING_WORDS: &str = "thinking thoughts thought reasoning think fold folded hide hidden show shown";
pub(in crate::settings_ui) const CALLS: &str = "Calls in a Thread";
pub(in crate::settings_ui) const CALLS_ABOUT: &str =
    "Grouped: while the agent works, a run of calls is one line; press it to see them. Every call: a row for each. Diff focus: edits open. Detailed: commands too.";
pub(in crate::settings_ui) const CALLS_WORDS: &str = "calls call grouped group grouping every each run line rows tools thread chat work works working files read fold folded one many diff focus detailed density edits shells output";
/// Which calls leave the rows of a Thread: the ones that worked, all of them, or all of them and the thinking. The one that failed or that asks is never one of them.
pub(in crate::settings_ui) const HIDE_CALLS: &str = tr_const!("Hide calls");
pub(in crate::settings_ui) const HIDE_CALLS_ABOUT: &str =
    tr_const!("The ones that worked: only those leave the Thread. All: every call does. Answers only: the calls and the thinking. A call that failed or that asks always stays.");
pub(in crate::settings_ui) const HIDE_CALLS_WORDS: &str = "hide hidden calls call tools tool worked failed errors all answers only show shown rows thread work quiet clean verbose";
pub(in crate::settings_ui) const SWITCH_CARRIES: &str = "When I switch agent, carry";
pub(in crate::settings_ui) const SWITCH_CARRIES_ABOUT: &str =
    "Summary includes the changes. The palette's hand-off chooses for one Thread.";
pub(in crate::settings_ui) const SWITCH_CARRIES_WORDS: &str = "switch carry carries along agent change another hand off handoff everything summary plan thread chat context brief continue";
/// What the words under `When I switch agent, carry` need to be two lines of the app and no more: they are 76 characters of 12-point type, about 470 points of the app's face, and half of
/// that with the room that a word left at the end of a line wastes is 250. The row keeps its words that room (`words_room`) and the choice goes under them where it would leave them less:
/// with the 120 points that every row keeps, the words were five lines beside the choice at the 900 points of a window and the 480 (b3088, `08_A1013d_carry_900.png`).
pub(in crate::settings_ui) const SWITCH_CARRIES_ROOM: f32 = 250.0;
pub(in crate::settings_ui) const NEW_PAGE: &str = "New message at the top";
pub(in crate::settings_ui) const NEW_PAGE_ABOUT: &str = "A message you send rises to the top of the Thread and the answer grows under it. Off: the Thread stays at its end.";
pub(in crate::settings_ui) const NEW_PAGE_WORDS: &str = "page new message top rises send sent list end bottom follow scroll room thread chat answer";
/// The two rows about the keys of a Thread's field: which key sends (the other begins a new line), and what the key that sends does while the agent works.
pub(in crate::settings_ui) const SEND_WITH: &str = tr_const!("Send a message with");
pub(in crate::settings_ui) const SEND_WITH_WORDS: &str = "send key return enter command ctrl control shift new line newline message field submit paragraph write thread chat";
/// What the row says under its title, in the words of the system that the window runs on: Return and Command on a Mac, Enter and Ctrl on a PC.
pub(in crate::settings_ui) fn send_with_about() -> &'static str {
    send_with_about_as(crate::settings_ui::mac_only::windows_here())
}

/// `send_with_about` for a system that is Windows (`windows`) or is not: the system is a parameter so that one test says both.
pub(in crate::settings_ui) fn send_with_about_as(windows: bool) -> &'static str {
    if windows {
        tr!("Enter sends and Shift-Enter begins a new line; or Ctrl-Enter sends and Enter begins one.")
    } else {
        tr!("Return sends and Shift-Return begins a new line; or Command-Return sends and Return begins one.")
    }
}
pub(in crate::settings_ui) const SEND_WHILE_WORKING: &str = tr_const!("While the agent works");
pub(in crate::settings_ui) const SEND_WHILE_WORKING_ABOUT: &str =
    tr_const!("What the key that sends does with a message. Queue: it waits for the turn to end. Steer: it goes into the turn at once, where the agent takes a message in.");
pub(in crate::settings_ui) const SEND_WHILE_WORKING_WORDS: &str = "queue steer send message while agent works working busy turn follow up interrupt return enter thread chat";
/// What `Send now` on a message that waits does while the agent works (`queue_send_now`): the turn is stopped and the message goes first, or it goes into the turn.
pub(in crate::settings_ui) const QUEUE_SEND_NOW: &str = tr_const!("Send now on a waiting message");
pub(in crate::settings_ui) const QUEUE_SEND_NOW_ABOUT: &str =
    tr_const!("Stop and send ends the turn and goes first. Steer puts the message into the turn.");
pub(in crate::settings_ui) const QUEUE_SEND_NOW_WORDS: &str = "send now queue queued waiting message strip interrupt stop steer turn agent works working busy first thread chat";
/// The two rows about how the lines of a Thread are set: how wide the column is, and whether long lines of code wrap.
pub(in crate::settings_ui) const THREAD_WIDTH: &str = tr_const!("Thread width");
pub(in crate::settings_ui) const THREAD_WIDTH_ABOUT: &str = tr_const!("How wide the messages and the field are. Wide uses the whole pane.");
pub(in crate::settings_ui) const THREAD_WIDTH_WORDS: &str = "width wide narrow normal column messages message thread chat pane text line length measure read margin";
pub(in crate::settings_ui) const WRAP_CODE: &str = tr_const!("Wrap long lines");
pub(in crate::settings_ui) const WRAP_CODE_ABOUT: &str =
    tr_const!("Long lines of code, of a diff and of what a command printed wrap to the next line. Off: a block of code scrolls along and the others are cut.");
pub(in crate::settings_ui) const WRAP_CODE_WORDS: &str = "wrap long lines code block diff diffs scroll sideways horizontal cut truncate printed output command text";
/// The row of the search of what was said in the Threads (find anything): the one search finds a message by its words, out of an index that is
/// one file in Cursio's data folder. The row says who can read it, that it stays here and what off does (his A1013d: not what the search finds, which the title says, and not where the file lies).
pub(in crate::settings_ui) const SEARCH_THREADS: &str = "Search the words of Threads";
pub(in crate::settings_ui) const SEARCH_THREADS_ABOUT: &str = "The index is a file only you can read; it never leaves this Mac. Off deletes it.";
/// What the row says under its title, as the system that the window runs on says it: the index stays on this Mac, or on this computer. The row and the search's copy of it read it from here.
pub(in crate::settings_ui) fn search_threads_about() -> &'static str {
    search_threads_about_as(crate::settings_ui::mac_only::windows_here())
}

/// `search_threads_about` for a system that is Windows (`windows`) or is not: the system is a parameter so that one test says both.
pub(in crate::settings_ui) fn search_threads_about_as(windows: bool) -> &'static str {
    if windows {
        "The index is a file only you can read; it never leaves this computer. Off deletes it."
    } else {
        SEARCH_THREADS_ABOUT
    }
}
pub(in crate::settings_ui) const SEARCH_THREADS_WORDS: &str = "search find anything words said messages threads thread chat sessions history index palette privacy private local disk file data folder delete forget off";
pub(in crate::settings_ui) const RETRY_TURNS: &str = "Retry when the server fails";
pub(in crate::settings_ui) const RETRY_TURNS_ABOUT: &str =
    "A turn that the service failed before the agent did anything is sent again, up to 3 times, after 8, 16 and 32 seconds. Off: you press Try again.";
pub(in crate::settings_ui) const RETRY_TURNS_WORDS: &str =
    "retry retries again resend try failed failure fails server service overloaded connection network dropped timed out wait turn thread chat automatic";
pub(in crate::settings_ui) const LET_SLEEP: &str = "Let idle Threads sleep";
pub(in crate::settings_ui) const LET_SLEEP_ABOUT: &str = "A Thread that has been quiet lets its agent go to save memory. Your next message wakes it.";
pub(in crate::settings_ui) const LET_SLEEP_WORDS: &str = "sleep asleep idle quiet memory ram wake agent thread let go save off minutes";
pub(in crate::settings_ui) const RESUME_AGENTS: &str = "Carry on agents after a restart";
pub(in crate::settings_ui) const RESUME_AGENTS_ABOUT: &str = "Starts each agent back in its session when Cursio reopens";
pub(in crate::settings_ui) const RESUME_AGENTS_WORDS: &str = "resume restore restart session carry on continue reboot crash last";
/// The row that asks before a cold resume (`ask_before_cold_resume`, b2780): its title, the line under it and the words that find it.
pub(in crate::settings_ui) const ASK_COLD: &str = tr_const!("Ask before an old Thread");
pub(in crate::settings_ui) const ASK_COLD_ABOUT: &str = tr_const!("Claude Code asks first when you go back to a Thread that was quiet for an hour or more, as its next message costs more");
pub(in crate::settings_ui) const ASK_COLD_WORDS: &str = "ask question cold resume old idle quiet hour cache expired claude thread conversation cost expensive confirm";
/// The row that offers to compact a Thread that went quiet (`offer_compact`, b2837): its title, the line under it and the words that find it.
pub(in crate::settings_ui) const OFFER_COMPACT: &str = tr_const!("Offer to compact a quiet Thread");
pub(in crate::settings_ui) const OFFER_COMPACT_ABOUT: &str = tr_const!("A Thread that has been quiet for a while and holds a lot offers to compact; nothing is sent until you press Compact");
pub(in crate::settings_ui) const OFFER_COMPACT_WORDS: &str =
    "offer compact compaction summarize summary shrink context window full large long idle quiet thread conversation tokens cost cache expired command ask card";
/// Whether a reply draws the visuals that an agent wrote (`draw_visuals`): the row says what it is and that what it draws has no network.
pub(in crate::settings_ui) const DRAW_VISUALS: &str = tr_const!("Draw visuals in replies");
pub(in crate::settings_ui) const DRAW_VISUALS_ABOUT: &str = tr_const!("A chart, mockup or demo that an agent draws in a reply is shown in place, in a view with no network.");
pub(in crate::settings_ui) const DRAW_VISUALS_WORDS: &str = "visual visuals draw drawn drawing chart charts graph diagram mockup demo html picture reply replies agent thread chat inline web view network sandbox";

/// The three blocks at the end of the fold, by what a search lists them as.
pub(in crate::settings_ui) const ADD_AGENT: &str = "Add a Thread agent";
pub(in crate::settings_ui) const ADD_AGENT_WORDS: &str = "catalogue add own custom thread chat agent acp command program arguments environment variable name";
pub(in crate::settings_ui) const PROGRAMS: &str = "Programs to follow";
pub(in crate::settings_ui) const PROGRAMS_WORDS: &str = "programs agents follow track names custom";
pub(in crate::settings_ui) const PALETTE_AGENTS: &str = "Agents in the palette";
pub(in crate::settings_ui) const PALETTE_AGENTS_WORDS: &str = "palette command start launch agents custom";

/// Whether a row inside `More` is not as it starts: that is what makes the fold open when the page is (`advanced_set`, the one rule of every
/// fold of the Settings pages), so that something a person changed is never behind a line they have to find. Each key is read the way its
/// row reads it and set beside what an empty file says, so the rule follows a default that moves. `tell_agents` is left out on purpose:
/// the Set up switch of an agent's row, which is above the fold, writes it, and the fold would open under the hand that pressed there. The
/// form for an agent of your own has no state, and the limits of the checkpoints (a row of two values) are set in the file only, which is
/// why a limit that was moved is a reason to open the fold: nothing else on the page says it.
pub(in crate::settings_ui) fn more_is_set(config: &Config) -> bool {
    let start = Config::default();
    !config.agent_programs.is_empty()
        || !config.agents.is_empty()
        || config.agents_may_focus != start.agents_may_focus
        || config.agents_name_tabs != start.agents_name_tabs
        || config.remote_control != start.remote_control
        || !config.custom_instructions_text().is_empty()
        || crate::hint::Line::SWITCHED.into_iter().any(|line| config.tells(line) != start.tells(line))
        || config.checkpoints_in_chats() != start.checkpoints_in_chats()
        || config.search_threads() != start.search_threads()
        || Limits::from_config(config) != Limits::from_config(&start)
        || config.show_thoughts() != start.show_thoughts()
        || config.thread_calls() != start.thread_calls()
        || config.hide_calls() != start.hide_calls()
        || config.switch_carries() != start.switch_carries()
        || config.new_page() != start.new_page()
        || config.send_with() != start.send_with()
        || config.send_while_working() != start.send_while_working()
        || config.queue_send_now() != start.queue_send_now()
        || config.thread_width() != start.thread_width()
        || config.wrap_code() != start.wrap_code()
        || config.retry_failed_turns() != start.retry_failed_turns()
        || config.thread_sleep() != start.thread_sleep()
        || config.resume_agents() != start.resume_agents()
        || config.ask_before_cold_resume != start.ask_before_cold_resume
        || config.offer_compact != start.offer_compact
        || config.draw_visuals != start.draw_visuals
        || config.orchestration.enabled != start.orchestration.enabled
        || config.orchestration.max_depth != start.orchestration.max_depth
        || config.orchestration.max_children != start.orchestration.max_children
        || config.orchestration.helpers_open != start.orchestration.helpers_open
        || config.max_working_threads() != start.max_working_threads()
        || config.orchestration.helpers_close != start.orchestration.helpers_close
}

/// Whether the row of `More` that a project may say for itself (the checkpoints' switch) reads otherwise in the folder that `This project`
/// shows than it does in the general settings: the project's own reason for the fold to be open (`SettingsView::project_groups`), as
/// `more_is_set` is the general one. A project that says nothing, or says what the general settings say, is no reason: the row would be
/// the one that the page shows in All projects.
pub(in crate::settings_ui) fn more_differs_here(here: &View, general: &View) -> bool {
    here.is_set(Key::Checkpoints) && here.checkpoints_in_chats() != general.checkpoints_in_chats()
}

impl SettingsView {
    /// The fold: the page's group of advanced settings, called More.
    pub(in crate::settings_ui) fn agents_more(&self, window: &Window, cx: &mut Context<Self>) -> Item {
        let config = &self.config;
        let mut inside: Vec<Item> = Vec::new();
        // What agents are told at the start of a session, and how far they may go in starting agents of their own; then Undo. A fold is one
        // card of rows and draws no heading, so the headings of those two groups are not carried in (each row says what it is).
        let rows_of = |items: Vec<Item>| items.into_iter().filter(|item| !matches!(item, Item::Heading(_))).collect::<Vec<_>>();
        inside.extend(rows_of(self.teach_items(cx)));
        // What the person tells every agent besides, in their own words: one text, after what Cursio itself tells them (b2751).
        inside.push(Item::Block {
            label: tr!(crate::settings_ui::instructions_row::CUSTOM_INSTRUCTIONS),
            words: crate::settings_ui::instructions_row::CUSTOM_INSTRUCTIONS_WORDS,
            body: self.custom_instructions_block(window, cx).into_any_element(),
        });
        inside.extend(rows_of(self.checkpoint_items(cx)));
        // The words said in the Threads, which the one search finds a message by: an index on the disk, kept apart from the checkpoints' above.
        let search_threads = self.switch("search-threads", config.search_threads(), Pick::SearchThreads, cx);
        inside.push(words_named(self.row(SEARCH_THREADS, search_threads_about(), SEARCH_THREADS_WORDS, search_threads), "settings-words-search-threads"));
        // What a Thread shows of the agent: its own choice, beside the one for Undo above it. (Whether an agent thinks, and how deeply,
        // is the agent's own: this is only whether the Thread has a row for what it thought.)
        let show_thoughts = self.switch("settings-show-thoughts", config.show_thoughts(), Pick::ShowThoughts, cx);
        inside.push(self.row(SHOW_THINKING, SHOW_THINKING_ABOUT, SHOW_THINKING_WORDS, show_thoughts));
        let calls = self.segments(
            "settings-thread-calls",
            &[("Grouped", ThreadCalls::Grouped), ("Every call", ThreadCalls::Every), (tr!("Diff focus"), ThreadCalls::DiffFocus), (tr!("Detailed"), ThreadCalls::Detailed)],
            config.thread_calls(),
            Pick::ThreadCalls,
            cx,
        );
        inside.push(self.row(CALLS, CALLS_ABOUT, CALLS_WORDS, calls));
        // Which of the calls have a row at all: beside the choice of how they are set, which it follows. Four words are a select, as the page's other long choices are.
        let hide_calls = self.segments(
            "settings-hide-calls",
            &[(tr!("Off"), HideCalls::Nothing), (tr!("The ones that worked"), HideCalls::Worked), (tr!("All"), HideCalls::All), (tr!("Answers only"), HideCalls::Answers)],
            config.hide_calls(),
            Pick::HideCalls,
            cx,
        );
        inside.push(self.row(tr!(HIDE_CALLS), tr!(HIDE_CALLS_ABOUT), HIDE_CALLS_WORDS, hide_calls));
        let new_page = self.switch("settings-new-page", config.new_page(), Pick::NewPage, cx);
        inside.push(self.row(NEW_PAGE, NEW_PAGE_ABOUT, NEW_PAGE_WORDS, new_page));
        let retry_turns = self.switch("settings-retry-turns", config.retry_failed_turns(), Pick::RetryTurns, cx);
        inside.push(self.row(RETRY_TURNS, RETRY_TURNS_ABOUT, RETRY_TURNS_WORDS, retry_turns));
        let let_sleep = self.segments(
            "settings-thread-sleep",
            &[("Off", ThreadSleep::Off), ("After 10 minutes", ThreadSleep::After10), ("After 30 minutes", ThreadSleep::After30)],
            config.thread_sleep(),
            Pick::ThreadSleep,
            cx,
        );
        inside.push(self.row(LET_SLEEP, LET_SLEEP_ABOUT, LET_SLEEP_WORDS, let_sleep));
        // What goes along when a Thread goes on with another agent: after the Thread's own choices above, which keep their places one after the other.
        let switch_carries = self.segments(
            "settings-switch-carries",
            &[("Everything", SwitchCarries::Everything), ("Summary", SwitchCarries::Summary), ("Plan", SwitchCarries::Plan)],
            config.switch_carries(),
            Pick::SwitchCarries,
            cx,
        );
        let carries_row = self.row(SWITCH_CARRIES, SWITCH_CARRIES_ABOUT, SWITCH_CARRIES_WORDS, switch_carries);
        inside.push(words_room(words_named(carries_row, "settings-words-switch-carries"), SWITCH_CARRIES_ROOM));
        // The keys of the field of a Thread: which key sends, and what it does while the agent works. They follow the Thread's own choices above, whose places are pinned one after the other.
        let send_with = self.segments(
            "settings-send-with",
            &[(chord_or(tr!("Return"), "enter"), SendWith::Return), (chord_or(tr!("Command-Return"), "ctrl-enter"), SendWith::CommandReturn)],
            config.send_with(),
            Pick::SendWith,
            cx,
        );
        inside.push(self.row(tr!(SEND_WITH), send_with_about(), SEND_WITH_WORDS, send_with));
        let send_while_working = self.segments(
            "settings-send-while-working",
            &[(tr!("Queue"), SendWhileWorking::Queue), (tr!("Steer"), SendWhileWorking::Steer)],
            config.send_while_working(),
            Pick::SendWhileWorking,
            cx,
        );
        inside.push(self.row(tr!(SEND_WHILE_WORKING), tr!(SEND_WHILE_WORKING_ABOUT), SEND_WHILE_WORKING_WORDS, send_while_working));
        // What the press on Send now of a line of the queue does, beside the keys of the field that it is the other half of.
        let queue_send_now = self.segments(
            "settings-queue-send-now",
            &[(tr!("Stop and send"), QueueSendNow::Interrupt), (tr!("Steer"), QueueSendNow::Steer)],
            config.queue_send_now(),
            Pick::QueueSendNow,
            cx,
        );
        inside.push(self.row(tr!(QUEUE_SEND_NOW), tr!(QUEUE_SEND_NOW_ABOUT), QUEUE_SEND_NOW_WORDS, queue_send_now));
        // How the lines of a Thread are set: how wide the column is, and whether the long lines of code wrap.
        let thread_width = self.segments(
            "settings-thread-width",
            &[(tr!("Narrow"), ThreadWidth::Narrow), (tr!("Normal"), ThreadWidth::Normal), (tr!("Wide"), ThreadWidth::Wide)],
            config.thread_width(),
            Pick::ThreadWidth,
            cx,
        );
        inside.push(self.row(tr!(THREAD_WIDTH), tr!(THREAD_WIDTH_ABOUT), THREAD_WIDTH_WORDS, thread_width));
        let wrap_code = self.switch("settings-wrap-code", config.wrap_code(), Pick::WrapCode, cx);
        inside.push(self.row(tr!(WRAP_CODE), tr!(WRAP_CODE_ABOUT), WRAP_CODE_WORDS, wrap_code));
        let resume_agents = self.switch("resume-agents", config.resume_agents(), Pick::ResumeAgents, cx);
        inside.push(self.row(RESUME_AGENTS, RESUME_AGENTS_ABOUT, RESUME_AGENTS_WORDS, resume_agents));
        let ask_cold = self.switch("ask-cold-resume", config.ask_before_cold_resume, Pick::AskBeforeColdResume, cx);
        inside.push(self.row(ASK_COLD, ASK_COLD_ABOUT, ASK_COLD_WORDS, ask_cold));
        // The next row is about the same quiet Thread: it offers to compact it once it is large (b2837).
        let offer_compact = self.switch("settings-offer-compact", config.offer_compact, Pick::OfferCompact, cx);
        inside.push(self.row(tr!(OFFER_COMPACT), tr!(OFFER_COMPACT_ABOUT), OFFER_COMPACT_WORDS, offer_compact));
        // What a reply draws of what an agent wrote as a visual: off, the block stays code.
        let draw_visuals = self.switch("settings-draw-visuals", config.draw_visuals, Pick::DrawVisuals, cx);
        inside.push(self.row(tr!(DRAW_VISUALS), tr!(DRAW_VISUALS_ABOUT), DRAW_VISUALS_WORDS, draw_visuals));
        // The form of an agent of your own, which programs are followed, and which the palette starts.
        inside.push(Item::Block { label: ADD_AGENT, words: ADD_AGENT_WORDS, body: self.catalogue_form(window, cx).into_any_element() });
        inside.push(Item::Block { label: PROGRAMS, words: PROGRAMS_WORDS, body: self.programs(window, cx).into_any_element() });
        inside.push(Item::Block { label: PALETTE_AGENTS, words: PALETTE_AGENTS_WORDS, body: self.palette_agents(window, cx).into_any_element() });
        self.advanced_titled(ADVANCED_AGENTS, "More", MORE_ABOUT, inside, cx)
    }

    /// The fold is open, as a search that went to a row in it leaves it, and as a form that is typed in is: what is typed in a shut fold is
    /// not on the screen.
    pub(in crate::settings_ui) fn open_more(&mut self) {
        self.expanded_advanced.insert(ADVANCED_AGENTS);
    }
}

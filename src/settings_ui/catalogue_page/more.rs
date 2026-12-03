//! The fold at the end of the Agents page, `More`: everything that is not the list of agents. What agents are told at the start of a
//! session and how far they may go in starting agents of their own, Undo's checkpoints, what a Thread shows of the agent's work, whether a
//! message you send rises to the top of it, the restart, an agent of your own, the programs that are followed and the ones the palette
//! starts. Nothing is gone from the page: it is behind one line that says what is in it, a search finds each row and opens the fold on the
//! hit (the group is `ADVANCED_AGENTS`, whose line a script presses as `settings-advanced-agents`), and a fold that holds something the
//! person set is open when the page is (`more_is_set` says when).

use super::*;
use crate::checkpoint::Limits;
use crate::config::{DiffView, HideCalls, QueueSendNow, SendWhileWorking, SendWith, SwitchCarries, ThreadCalls, ThreadSleep, ThreadText, ThreadWidth};
use crate::config::project::{Key, View};
use crate::keymap::live::chord_or;

/// What the line of the fold says is in it, under its title.
pub(in crate::settings_ui) const MORE_ABOUT: &str = tr_const!("What agents are told, Undo, thinking, restarts, updates, agents of your own");

/// The rows of the page that are about a Thread and not about an agent: what it shows of the agent's work, where a message you send goes, and the
/// restart. Each is spelled once, for the row and for the search.
/// What a Thread shows of the agent's work, in ONE choice (his A1163d: `Show thinking`, `Calls in a Thread` and `Hide calls` were one fact in three rows): from the answers alone to every call
/// open to what it printed. The words of the three old titles stay among the words of the search (`in` too, which no other field of the row has), so a person who types one whole finds this row.
pub(in crate::settings_ui) const THREAD_SHOWS: &str = tr_const!("What a Thread shows");
/// What the row says under its title: what the word that stands does, so that a person reads one short sentence for the choice he has made and not a line about seven words (the row `Tab list` says what its
/// choice does the same way). No full stop, and short enough to stay in a line or two beside the choice in a window of 900 points. The page and the index of its search both read this one function.
pub(in crate::settings_ui) fn thread_shows_says(shows: ThreadCalls) -> &'static str {
    match shows {
        ThreadCalls::Answers => tr!("No thinking or calls; failures and asks stay"),
        ThreadCalls::Quiet => tr!("Calls that worked leave; thinking stays"),
        ThreadCalls::NoThinking => tr!("Calls as grouped, with no thinking"),
        ThreadCalls::Grouped => tr!("A run of calls is one line"),
        ThreadCalls::Every => tr!("Each call has a line of its own"),
        ThreadCalls::DiffFocus => tr!("Each call a line; edits open to their diff"),
        ThreadCalls::Detailed => tr!("Edits and commands open to what they show"),
    }
}
pub(in crate::settings_ui) const THREAD_SHOWS_WORDS: &str = "show shown shows thinking thoughts thought reasoning think hide hidden calls call thread chat agent work works working answers only quiet clean verbose worked failed errors all tools tool grouped group grouping every each run line rows files read fold folded one many diff focus detailed density edits shells output in";
pub(in crate::settings_ui) const SWITCH_CARRIES: &str = tr_const!("When I switch agent, carry");
pub(in crate::settings_ui) const SWITCH_CARRIES_ABOUT: &str =
    tr_const!("Summary includes the changes. The palette's hand-off chooses for one Thread.");
pub(in crate::settings_ui) const SWITCH_CARRIES_WORDS: &str = "switch carry carries along agent change another hand off handoff everything summary plan thread chat context brief continue";
/// What the words under `When I switch agent, carry` need to be two lines of the app and no more: they are 76 characters of 12-point type, about 470 points of the app's face, and half of
/// that with the room that a word left at the end of a line wastes is 250. The row keeps its words that room (`words_room`) and the choice goes under them where it would leave them less:
/// with the 120 points that every row keeps, the words were five lines beside the choice at the 900 points of a window and the 480 (b3088, `08_A1013d_carry_900.png`).
pub(in crate::settings_ui) const SWITCH_CARRIES_ROOM: f32 = 250.0;
pub(in crate::settings_ui) const NEW_PAGE: &str = tr_const!("New message at the top");
pub(in crate::settings_ui) const NEW_PAGE_ABOUT: &str = tr_const!("A message you send rises to the top of the Thread and the answer grows under it. Off: the Thread stays at its end.");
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
/// How big the agent's words are in a Thread, apart from the size of the window (`thread_text`): the row stands after the rows about how the lines of a Thread are set.
pub(in crate::settings_ui) const THREAD_TEXT: &str = tr_const!("Thread text size");
pub(in crate::settings_ui) const THREAD_TEXT_ABOUT: &str = tr_const!("How big the agent's words are in a Thread, apart from the size of the window. Your messages, code and the field keep their size.");
pub(in crate::settings_ui) const THREAD_TEXT_WORDS: &str = "thread text size font bigger larger smaller small large normal zoom reading words answer reply prose type letters accessibility";
/// How a change shows its two versions (`diff_view`): the row stands after the rows about how a Thread sets its lines, whose last words are about a diff too. The pane of the changes has a switch
/// for the same key; a press on either is written to the file and the other follows.
pub(in crate::settings_ui) const DIFF_VIEW: &str = tr_const!("Diff view");
pub(in crate::settings_ui) const DIFF_VIEW_ABOUT: &str = tr_const!("Unified: the old and the new lines one under the other. Split: side by side.");
pub(in crate::settings_ui) const DIFF_VIEW_WORDS: &str = "diff view unified split side by side one under the other changes change patch hunk compare versions old new lines files review";
/// Whether the empty field of a Thread offers the grey prediction of the next message (`suggest_next`): a switch that stands after `Diff view`, with the rows about what a Thread shows and how.
pub(in crate::settings_ui) const SUGGEST_NEXT: &str = tr_const!("Suggest next message");
pub(in crate::settings_ui) const SUGGEST_NEXT_ABOUT: &str =
    tr_const!("When a turn ends, the empty field shows in grey what the agent thinks you write next. Tab takes it. Off: the field stays empty.");
pub(in crate::settings_ui) const SUGGEST_NEXT_WORDS: &str =
    "suggest suggestion suggestions next message prediction predict ghost grey gray text autocomplete complete tab field follow up thread chat";
/// Which of the two cards at the top of a Thread are drawn while an answer is read (`sticky_prompt`, `sticky_todos`): two switches that stand after `Suggest next message`, one for each card.
pub(in crate::settings_ui) const STICKY_PROMPT: &str = tr_const!("Pin the message at the top");
pub(in crate::settings_ui) const STICKY_PROMPT_ABOUT: &str = tr_const!("While you read an answer, a card at the top of the Thread shows the message it answers. Off: no card.");
pub(in crate::settings_ui) const STICKY_PROMPT_WORDS: &str = "pin pinned sticky message question card top header thread chat answer reading scroll stays";
pub(in crate::settings_ui) const STICKY_TODOS: &str = tr_const!("Pin the to-dos at the top");
pub(in crate::settings_ui) const STICKY_TODOS_ABOUT: &str = tr_const!("The agent's list of to-dos stays at the top of the Thread, under the message, while you read. Off: the list is left out.");
pub(in crate::settings_ui) const STICKY_TODOS_WORDS: &str = "pin pinned sticky todos to-dos tasks plan list drawer card top header thread chat progress checklist stays";
/// The card of the windows that the agent looks at while it works with a computer (`computer_card`): one switch after the two cards that stick to the top. The row says where the card stands and that off
/// leaves it out; that the pictures are the agent's own is told in the file's template and in the reference, where a line has room for it.
pub(in crate::settings_ui) const COMPUTER_CARD: &str = tr_const!("Show the windows the agent looks at");
pub(in crate::settings_ui) const COMPUTER_CARD_ABOUT: &str = tr_const!("While the agent uses the computer, a card at the top right of the Thread shows each window it looks at. Off: no card.");
pub(in crate::settings_ui) const COMPUTER_CARD_WORDS: &str = "computer use screen screenshot picture pictures window windows card agent looks sees preview thread chat top right";
/// The spell check of the field of a Thread (`spell_check`): one switch after the status bar. The row says what is drawn and where the right word is; that the dictionary is the system's, that a word of code
/// or a name is left alone and that nothing is sent is told in the file's template and in the reference, where a line has room for it.
pub(in crate::settings_ui) const SPELL_CHECK: &str = tr_const!("Check spelling while typing");
pub(in crate::settings_ui) const SPELL_CHECK_ABOUT: &str = tr_const!("A wavy line under the words of the field that the system's dictionary does not know. Right click one for the right word. Off: no lines.");
pub(in crate::settings_ui) const SPELL_CHECK_WORDS: &str = "spell spelling check checker typo typos misspelled misspelling mistake mistakes dictionary underline wavy squiggle correct words field message thread chat";
/// The row of the search of what was said in the Threads (find anything): the one search finds a message by its words, out of an index that is
/// one file in Cursio's data folder. The row says who can read it, that it stays here and what off does (his A1013d: not what the search finds, which the title says, and not where the file lies).
pub(in crate::settings_ui) const SEARCH_THREADS: &str = tr_const!("Search the words of Threads");
pub(in crate::settings_ui) const SEARCH_THREADS_ABOUT: &str = tr_const!("The index is a file only you can read; it never leaves this Mac. Off deletes it.");
/// What the row says under its title, as the system that the window runs on says it: the index stays on this Mac, or on this computer. The row and the search's copy of it read it from here.
pub(in crate::settings_ui) fn search_threads_about() -> &'static str {
    search_threads_about_as(crate::settings_ui::mac_only::windows_here())
}

/// `search_threads_about` for a system that is Windows (`windows`) or is not: the system is a parameter so that one test says both.
pub(in crate::settings_ui) fn search_threads_about_as(windows: bool) -> &'static str {
    if windows {
        tr!("The index is a file only you can read; it never leaves this computer. Off deletes it.")
    } else {
        tr!(SEARCH_THREADS_ABOUT)
    }
}
pub(in crate::settings_ui) const SEARCH_THREADS_WORDS: &str = "search find anything words said messages threads thread chat sessions history index palette privacy private local disk file data folder delete forget off";
pub(in crate::settings_ui) const RETRY_TURNS: &str = tr_const!("Retry when the server fails");
pub(in crate::settings_ui) const RETRY_TURNS_ABOUT: &str =
    tr_const!("A turn that the service failed before the agent did anything is sent again, up to 3 times, after 8, 16 and 32 seconds. Off: you press Try again.");
pub(in crate::settings_ui) const RETRY_TURNS_WORDS: &str =
    "retry retries again resend try failed failure fails server service overloaded connection network dropped timed out wait turn thread chat automatic";
pub(in crate::settings_ui) const LET_SLEEP: &str = tr_const!("Let idle Threads sleep");
pub(in crate::settings_ui) const LET_SLEEP_ABOUT: &str = tr_const!("A Thread that has been quiet lets its agent go to save memory. Your next message wakes it.");
pub(in crate::settings_ui) const LET_SLEEP_WORDS: &str = "sleep asleep idle quiet memory ram wake agent thread let go save off minutes";
pub(in crate::settings_ui) const RESUME_AGENTS: &str = tr_const!("Carry on agents after a restart");
pub(in crate::settings_ui) const RESUME_AGENTS_ABOUT: &str = tr_const!("Starts each agent back in its session when Cursio reopens");
pub(in crate::settings_ui) const RESUME_AGENTS_WORDS: &str = "resume restore restart session carry on continue reboot crash last";
/// What the row `Press Return for me when I update an agent` says (`agent_update_return`; it stood on the About page, which is for the facts of this install, until b4532): what `Open in Terminal` (the way
/// of an update that needs the person) does with the line it types, what the switch adds, and where. The agents' own Update is not Cursio's download, so the row is never dimmed with the look for updates.
pub(in crate::settings_ui) const AGENT_RETURN_TITLE: &str = tr_const!("Press Return for me when I update an agent");
pub(in crate::settings_ui) const AGENT_RETURN_DETAIL: &str =
    tr_const!("Open in Terminal types an agent's own update line in a new tab; on, Cursio also presses Return there, in that tab only, so that the line runs while you watch");
pub(in crate::settings_ui) const AGENT_RETURN_WORDS: &str =
    "update agent agents return enter press run line tab terminal automatic automatically newer version type typed switch";
/// The row that offers to compact a Thread that went quiet (`offer_compact`, b2837): its title, the line under it and the words that find it.
pub(in crate::settings_ui) const OFFER_COMPACT: &str = tr_const!("Offer to compact a quiet Thread");
pub(in crate::settings_ui) const OFFER_COMPACT_ABOUT: &str = tr_const!("A Thread that has been quiet for a while and holds a lot offers to compact; nothing is sent until you press Compact");
pub(in crate::settings_ui) const OFFER_COMPACT_WORDS: &str =
    "offer compact compaction summarize summary shrink context window full large long idle quiet thread conversation tokens cost cache expired command ask card";
/// The row that starts OpenCode, omp and Pi inside a fence on a Mac (`fence_agents`, b1702): its title, the line under it and the words that find it. The title names the three agents,
/// because they are the ones that have no fence of their own; the line says what is let through and that the network is not touched, which is what a person has to know before turning it on.
pub(in crate::settings_ui) const FENCE_AGENTS: &str = tr_const!("Fence OpenCode, omp and Pi");
pub(in crate::settings_ui) const FENCE_AGENTS_ABOUT: &str =
    tr_const!("On a Mac they start where they can write only in the project, their own folders and temporary ones; the network stays open and a push over ssh may fail");
pub(in crate::settings_ui) const FENCE_AGENTS_WORDS: &str =
    "fence sandbox seatbelt sandbox-exec opencode omp pi oh-my-pi write files folder limit contain protect full safe permission start mac ssh network";
/// Whether a reply draws the visuals that an agent wrote (`draw_visuals`): the row says what it is and that what it draws has no network.
pub(in crate::settings_ui) const DRAW_VISUALS: &str = tr_const!("Draw visuals in replies");
pub(in crate::settings_ui) const DRAW_VISUALS_ABOUT: &str = tr_const!("A chart, mockup or demo that an agent draws in a reply is shown in place, in a view with no network.");
pub(in crate::settings_ui) const DRAW_VISUALS_WORDS: &str = "visual visuals draw drawn drawing chart charts graph diagram mockup demo html picture reply replies agent thread chat inline web view network sandbox";
/// Whether the empty Thread has a quiet line of tips under its field (`show_tips`, b3395): the row says what it is and what off does.
pub(in crate::settings_ui) const SHOW_TIPS: &str = tr_const!("Show tips in a new Thread");
pub(in crate::settings_ui) const SHOW_TIPS_ABOUT: &str = tr_const!("One quiet line under the field of an empty Thread, changing by itself. Off: the field stands alone.");
pub(in crate::settings_ui) const SHOW_TIPS_WORDS: &str = "tips tip hint hints line empty new thread chat field rotate rotating changing quiet suggestion suggestions help learn under screen cross dismiss";
/// Whether a Thread that is started where no project is works in a folder made for it (`scratch_threads`, b3799): the row says what it is and what off does. It stands after the tips, the other row about a new Thread.
pub(in crate::settings_ui) const SCRATCH_THREADS: &str = tr_const!("Folder for a Thread with no project");
pub(in crate::settings_ui) const SCRATCH_THREADS_ABOUT: &str = tr_const!("A Thread started where no project is works in a folder made for it, not in your home folder. Off: it works where you started it.");
pub(in crate::settings_ui) const SCRATCH_THREADS_WORDS: &str = "scratch thread threads folder folders own project projects home no start started new made temporary turn into project files agent writes";
/// Whether a Thread has its status bar in the foot line under the field (`show_status_bar`, b3559): where it works and where the work will run.
pub(in crate::settings_ui) const SHOW_STATUS_BAR: &str = tr_const!("Show the status bar in a Thread");
pub(in crate::settings_ui) const SHOW_STATUS_BAR_ABOUT: &str = tr_const!("Where the Thread works, the folder and the branch, and where it runs, under the field. Off: the line has the rest.");
pub(in crate::settings_ui) const SHOW_STATUS_BAR_WORDS: &str = "status bar line foot footer branch folder worktree git where works runs run computer mac place chain thread chat field hide show under segment";

/// The three blocks at the end of the fold, by what a search lists them as.
pub(in crate::settings_ui) const ADD_AGENT: &str = tr_const!("Add an agent\u{2026}");
pub(in crate::settings_ui) const ADD_AGENT_WORDS: &str = "catalogue add own custom thread chat agent acp command program arguments environment variable name";
pub(in crate::settings_ui) const PROGRAMS: &str = tr_const!("Programs to follow");
pub(in crate::settings_ui) const PROGRAMS_WORDS: &str = "programs agents follow track names custom";
pub(in crate::settings_ui) const PALETTE_AGENTS: &str = tr_const!("Agents in the palette");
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
        || config.prompts.get("git_commit").is_some()
        || config.prompts.get("git_pull_request").is_some()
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
        || config.thread_text() != start.thread_text()
        || config.diff_view != start.diff_view
        || config.suggest_next() != start.suggest_next()
        || config.sticky_prompt() != start.sticky_prompt()
        || config.sticky_todos() != start.sticky_todos()
        || config.computer_card() != start.computer_card()
        || config.spell_check() != start.spell_check()
        || config.retry_failed_turns() != start.retry_failed_turns()
        || config.thread_sleep() != start.thread_sleep()
        || config.resume_agents() != start.resume_agents()
        || config.agent_update_return() != start.agent_update_return()
        || config.offer_compact != start.offer_compact
        || config.fence_agents != start.fence_agents
        || config.draw_visuals != start.draw_visuals
        || config.show_tips != start.show_tips
        || config.scratch_threads() != start.scratch_threads()
        || config.show_status_bar != start.show_status_bar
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
        // The words of the two asks of the Changes view that are put on the agent's line (`[prompts]`), in the person's own words: after the instructions, which are the same kind of text.
        inside.push(Item::Block {
            label: tr!(crate::settings_ui::ask_words::ASK_WORDS),
            words: crate::settings_ui::ask_words::ASK_WORDS_WORDS,
            body: self.ask_words_block(window, cx).into_any_element(),
        });
        inside.extend(rows_of(self.checkpoint_items(cx)));
        // The words said in the Threads, which the one search finds a message by: an index on the disk, kept apart from the checkpoints' above.
        let search_threads = self.switch("search-threads", config.search_threads(), Pick::SearchThreads, cx);
        inside.push(words_named(self.row(tr!(SEARCH_THREADS), search_threads_about(), SEARCH_THREADS_WORDS, search_threads), "settings-words-search-threads"));
        // What a Thread shows of the agent's work, in ONE choice that stands beside the one for Undo above it (his A1163d: it was three rows, `Show thinking`, `Calls in a Thread` and `Hide calls`; whether an agent
        // thinks, and how deeply, is the agent's own: this is only whether the Thread has a row for what it thought and for its calls). The words go from the least shown to the most. A press writes
        // the one key and takes the two older ones out of the file; the Reset is the row's own (the weighing of a pick gives none to one that takes a key out), there while any of the three keys is not as a file that says
        // nothing reads, and it takes the three out.
        let shows = self.segments(
            "settings-thread-calls",
            &[
                (tr!("Answers only"), ThreadCalls::Answers),
                (tr!("Quiet"), ThreadCalls::Quiet),
                (tr!("No thinking"), ThreadCalls::NoThinking),
                (tr!("Grouped"), ThreadCalls::Grouped),
                (tr!("Every call"), ThreadCalls::Every),
                (tr!("Diff focus"), ThreadCalls::DiffFocus),
                (tr!("Detailed"), ThreadCalls::Detailed),
            ],
            config.thread_shows(),
            Pick::ThreadCalls,
            cx,
        );
        let start = Config::default();
        let shows_moved = config.thread_shows() != start.thread_shows() || config.show_thoughts() != start.show_thoughts() || config.hide_calls() != HideCalls::Nothing;
        let shows_reset = shows_moved.then(|| Pick::ResetRow(vec![("", "thread_calls"), ("", "show_thoughts"), ("", "hide_calls")]));
        let shows = self.with_reset("settings-thread-calls", shows, shows_reset, cx);
        inside.push(self.row(tr!(THREAD_SHOWS), thread_shows_says(config.thread_shows()), THREAD_SHOWS_WORDS, shows));
        let new_page = self.switch("settings-new-page", config.new_page(), Pick::NewPage, cx);
        inside.push(self.row(tr!(NEW_PAGE), tr!(NEW_PAGE_ABOUT), NEW_PAGE_WORDS, new_page));
        let retry_turns = self.switch("settings-retry-turns", config.retry_failed_turns(), Pick::RetryTurns, cx);
        inside.push(self.row(tr!(RETRY_TURNS), tr!(RETRY_TURNS_ABOUT), RETRY_TURNS_WORDS, retry_turns));
        let let_sleep = self.segments(
            "settings-thread-sleep",
            &[(tr!("Off"), ThreadSleep::Off), (tr!("After 10 minutes"), ThreadSleep::After10), (tr!("After 30 minutes"), ThreadSleep::After30)],
            config.thread_sleep(),
            Pick::ThreadSleep,
            cx,
        );
        inside.push(self.row(tr!(LET_SLEEP), tr!(LET_SLEEP_ABOUT), LET_SLEEP_WORDS, let_sleep));
        // What goes along when a Thread goes on with another agent: after the Thread's own choices above, which keep their places one after the other.
        let switch_carries = self.segments(
            "settings-switch-carries",
            &[(tr!("Everything"), SwitchCarries::Everything), (tr!("Summary"), SwitchCarries::Summary), (tr!("Plan"), SwitchCarries::Plan)],
            config.switch_carries(),
            Pick::SwitchCarries,
            cx,
        );
        let carries_row = self.row(tr!(SWITCH_CARRIES), tr!(SWITCH_CARRIES_ABOUT), SWITCH_CARRIES_WORDS, switch_carries);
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
        // How big the agent's words are, apart from the window: beside the rows about how the lines of a Thread are set.
        let thread_text = self.segments(
            "settings-thread-text",
            &[(tr!("Small"), ThreadText::Small), (tr!("Normal"), ThreadText::Normal), (tr!("Large"), ThreadText::Large)],
            config.thread_text(),
            Pick::ThreadText,
            cx,
        );
        inside.push(self.row(tr!(THREAD_TEXT), tr!(THREAD_TEXT_ABOUT), THREAD_TEXT_WORDS, thread_text));
        // How a change shows its two versions: the key the pane of the changes has its own switch for, after the rows about the lines of code.
        let diff_view = self.segments(
            "settings-diff-view",
            &[(tr!("Unified"), DiffView::Unified), (tr!("Split"), DiffView::Split)],
            config.diff_view,
            Pick::DiffView,
            cx,
        );
        inside.push(self.row(tr!(DIFF_VIEW), tr!(DIFF_VIEW_ABOUT), DIFF_VIEW_WORDS, diff_view));
        // What the field of a Thread offers when it is empty: the agent's guess of the next message, in grey.
        let suggest_next = self.switch("settings-suggest-next", config.suggest_next(), Pick::SuggestNext, cx);
        inside.push(self.row(tr!(SUGGEST_NEXT), tr!(SUGGEST_NEXT_ABOUT), SUGGEST_NEXT_WORDS, suggest_next));
        // The two cards that stick to the top of a Thread while an answer is read: the message it answers, and the agent's to-dos under it.
        let sticky_prompt = self.switch("settings-sticky-prompt", config.sticky_prompt(), Pick::StickyPrompt, cx);
        inside.push(self.row(tr!(STICKY_PROMPT), tr!(STICKY_PROMPT_ABOUT), STICKY_PROMPT_WORDS, sticky_prompt));
        let sticky_todos = self.switch("settings-sticky-todos", config.sticky_todos(), Pick::StickyTodos, cx);
        inside.push(self.row(tr!(STICKY_TODOS), tr!(STICKY_TODOS_ABOUT), STICKY_TODOS_WORDS, sticky_todos));
        // The card at the top right of a Thread that shows the windows the agent looks at while it works with a computer.
        let computer_card = self.switch("settings-computer-card", config.computer_card(), Pick::ComputerCard, cx);
        inside.push(self.row(tr!(COMPUTER_CARD), tr!(COMPUTER_CARD_ABOUT), COMPUTER_CARD_WORDS, computer_card));
        let resume_agents = self.switch("resume-agents", config.resume_agents(), Pick::ResumeAgents, cx);
        inside.push(self.row(tr!(RESUME_AGENTS), tr!(RESUME_AGENTS_ABOUT), RESUME_AGENTS_WORDS, resume_agents));
        // What the agent's own `Update` does after it has typed the line: nothing, or presses Return in that tab. After the restart, the other row about an agent's life; off until it is turned on.
        let press = self.switch("settings-agent-update-return", config.agent_update_return(), Pick::AgentUpdateReturn, cx);
        inside.push(self.row(tr!(AGENT_RETURN_TITLE), tr!(AGENT_RETURN_DETAIL), AGENT_RETURN_WORDS, press));
        // A Thread that has been quiet and holds a lot offers to compact (b2837).
        let offer_compact = self.switch("settings-offer-compact", config.offer_compact, Pick::OfferCompact, cx);
        inside.push(self.row(tr!(OFFER_COMPACT), tr!(OFFER_COMPACT_ABOUT), OFFER_COMPACT_WORDS, offer_compact));
        // What the three agents that have no fence of their own may write once they run: off, they start as they always did (a Mac's own profile, `fence.rs`).
        let fence_agents = self.switch("settings-fence-agents", config.fence_agents, Pick::FenceAgents, cx);
        inside.push(self.row(tr!(FENCE_AGENTS), tr!(FENCE_AGENTS_ABOUT), FENCE_AGENTS_WORDS, fence_agents));
        // What a reply draws of what an agent wrote as a visual: off, the block stays code.
        let draw_visuals = self.switch("settings-draw-visuals", config.draw_visuals, Pick::DrawVisuals, cx);
        inside.push(self.row(tr!(DRAW_VISUALS), tr!(DRAW_VISUALS_ABOUT), DRAW_VISUALS_WORDS, draw_visuals));
        // The quiet line of tips under the field of an empty Thread: on, as Cursor's empty screen has it; off, the field stands alone.
        let show_tips = self.switch("settings-show-tips", config.show_tips, Pick::ShowTips, cx);
        inside.push(self.row(tr!(SHOW_TIPS), tr!(SHOW_TIPS_ABOUT), SHOW_TIPS_WORDS, show_tips));
        // Where a Thread that is started with no project works (b3799): in a folder made for it, which the file's own word keeps; it is a row about a new Thread, after the tips.
        let scratch_threads = self.switch("settings-scratch-threads", config.scratch_threads(), Pick::ScratchThreads, cx);
        inside.push(self.row(tr!(SCRATCH_THREADS), tr!(SCRATCH_THREADS_ABOUT), SCRATCH_THREADS_WORDS, scratch_threads));
        // The status bar of a Thread: where it works and where the work will run, in the foot line under the field; on, as it always stood; off, the line has the rest.
        let show_status_bar = self.switch("settings-show-status-bar", config.show_status_bar, Pick::ShowStatusBar, cx);
        inside.push(self.row(tr!(SHOW_STATUS_BAR), tr!(SHOW_STATUS_BAR_ABOUT), SHOW_STATUS_BAR_WORDS, show_status_bar));
        // The wavy line under the words of the field that the system's dictionary calls wrong; off, as the field has always been. The right word in the menu of the right button is there with it on or off.
        let spell_check = self.switch("settings-spell-check", config.spell_check(), Pick::SpellCheck, cx);
        inside.push(self.row(tr!(SPELL_CHECK), tr!(SPELL_CHECK_ABOUT), SPELL_CHECK_WORDS, spell_check));
        // The form of an agent of your own, which programs are followed, and which the palette starts.
        inside.push(Item::Block { label: tr!(ADD_AGENT), words: ADD_AGENT_WORDS, body: self.catalogue_form(window, cx).into_any_element() });
        inside.push(Item::Block { label: tr!(PROGRAMS), words: PROGRAMS_WORDS, body: self.programs(window, cx).into_any_element() });
        inside.push(Item::Block { label: tr!(PALETTE_AGENTS), words: PALETTE_AGENTS_WORDS, body: self.palette_agents(window, cx).into_any_element() });
        // The way out of every agent at once stands last: it undoes what the rows above and the page's Set up did, and the question it asks is its own sheet (`leave.rs`).
        inside.push(self.leave_agents_row(cx));
        self.advanced_titled(ADVANCED_AGENTS, tr!("More"), tr!(MORE_ABOUT), inside, cx)
    }

    /// The fold is open, as a search that went to a row in it leaves it, and as a form that is typed in is: what is typed in a shut fold is
    /// not on the screen.
    pub(in crate::settings_ui) fn open_more(&mut self) {
        self.expanded_advanced.insert(ADVANCED_AGENTS);
    }
}

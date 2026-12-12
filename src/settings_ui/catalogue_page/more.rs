//! The fold at the end of the page for every agent, `More`: everything that is not the card of what holds for all of them. The five lines of the note that agents are told and the caps on agents that
//! start agents, Undo's checkpoints, what a Thread shows of the agent's work, whether a message you send rises to the top of it, the restart, an agent of your own, the programs that are
//! followed and the ones the palette starts. Nothing is gone from the page: it is behind one line that says what is in it, a search finds each row and opens the fold on the
//! hit (the group is `ADVANCED_AGENTS`, whose line a script presses as `settings-advanced-agents`), and a fold that holds something the
//! person set is open when the page is (`more_is_set` says when).

use super::*;
use crate::checkpoint::Limits;
use crate::config::{DiffView, HideCalls, QueueSendNow, SendWhileWorking, SendWith, SwitchCarries, ThreadCalls, ThreadSleep, ThreadText, ThreadWidth};
use crate::config::project::{Key, View};
use crate::keymap::live::chord_or;

/// The titles of the parts of the fold that this file fills (the helpers and the lines of the note are in `teach_page`).
const UNDO_PART: &str = tr_const!("Undo");
const THREAD_PART: &str = tr_const!("Thread");
const MESSAGES_PART: &str = tr_const!("Messages");
const SESSIONS_PART: &str = tr_const!("Sessions");
const YOURS_PART: &str = tr_const!("Your agents");

/// The rows of the page that are about a Thread and not about an agent: what it shows of the agent's work, where a message you send goes, and the
/// restart. Each is spelled once, for the row and for the search.
/// What a Thread shows of the agent's work, in ONE choice (his A1163d: `Show thinking`, `Calls in a Thread` and `Hide calls` were one fact in three rows): from the answers alone to every call
/// open to what it printed. The words of the three old titles stay among the words of the search (`in` too, which no other field of the row has), so a person who types one whole finds this row.
pub(in crate::settings_ui) const THREAD_SHOWS: &str = tr_const!("Thread detail");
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
pub(in crate::settings_ui) const SWITCH_CARRIES: &str = tr_const!("Switching agents");
pub(in crate::settings_ui) const SWITCH_CARRIES_ABOUT: &str =
    tr_const!("Summary includes the changes. The palette's hand-off chooses for one Thread.");
pub(in crate::settings_ui) const SWITCH_CARRIES_WORDS: &str = "switch carry carries along agent change another hand off handoff everything summary plan thread chat context brief continue";
/// The two rows about the keys of a Thread's field: which key sends (the other begins a new line), and what the key that sends does while the agent works.
pub(in crate::settings_ui) const SEND_WITH: &str = tr_const!("Send with");
pub(in crate::settings_ui) const SEND_WITH_WORDS: &str = "send key return enter command ctrl control shift new line newline message field submit paragraph write thread chat";
/// What the row says under its title, in the words of the system that the window runs on: Return and Command on a Mac, Enter and Ctrl on a PC.
pub(in crate::settings_ui) fn send_with_about() -> &'static str {
    send_with_about_as(crate::settings_ui::mac_only::windows_here())
}

/// `send_with_about` for a system that is Windows (`windows`) or is not: the system is a parameter so that one test says both.
pub(in crate::settings_ui) fn send_with_about_as(windows: bool) -> &'static str {
    if windows {
        tr!("Enter sends, Shift-Enter adds a line; or Ctrl-Enter sends, Enter adds one.")
    } else {
        tr!("Return sends, Shift-Return adds a line; or Command-Return sends, Return adds one.")
    }
}
pub(in crate::settings_ui) const SEND_WHILE_WORKING: &str = tr_const!("While working");
pub(in crate::settings_ui) const SEND_WHILE_WORKING_ABOUT: &str = tr_const!("Queue: a message waits for the turn to end. Steer: it goes into the turn at once.");
pub(in crate::settings_ui) const SEND_WHILE_WORKING_WORDS: &str = "queue steer send message while agent works working busy turn follow up interrupt return enter thread chat";
/// What `Send now` on a message that waits does while the agent works (`queue_send_now`): the turn is stopped and the message goes first, or it goes into the turn.
pub(in crate::settings_ui) const QUEUE_SEND_NOW: &str = tr_const!("Send now");
pub(in crate::settings_ui) const QUEUE_SEND_NOW_ABOUT: &str =
    tr_const!("Stop and send ends the turn and goes first. Steer puts the message into the turn.");
pub(in crate::settings_ui) const QUEUE_SEND_NOW_WORDS: &str = "send now queue queued waiting message strip interrupt stop steer turn agent works working busy first thread chat";
/// The two rows about how the lines of a Thread are set: how wide the column is, and whether long lines of code wrap.
pub(in crate::settings_ui) const THREAD_WIDTH: &str = tr_const!("Thread width");
pub(in crate::settings_ui) const THREAD_WIDTH_ABOUT: &str = tr_const!("How wide the messages and the field are. Wide uses the whole pane.");
pub(in crate::settings_ui) const THREAD_WIDTH_WORDS: &str = "width wide narrow normal column messages message thread chat pane text line length measure read margin";
pub(in crate::settings_ui) const WRAP_CODE: &str = tr_const!("Wrap long lines");
pub(in crate::settings_ui) const WRAP_CODE_ABOUT: &str =
    tr_const!("Long lines of code and of a diff wrap to the next line.");
pub(in crate::settings_ui) const WRAP_CODE_WORDS: &str = "wrap long lines code block diff diffs scroll sideways horizontal cut truncate printed output command text";
/// How big the agent's words are in a Thread, apart from the size of the window (`thread_text`): the row stands after the rows about how the lines of a Thread are set.
pub(in crate::settings_ui) const THREAD_TEXT: &str = tr_const!("Thread text size");
pub(in crate::settings_ui) const THREAD_TEXT_ABOUT: &str = tr_const!("How big the agent's words are in a Thread; your messages and code keep their size.");
pub(in crate::settings_ui) const THREAD_TEXT_WORDS: &str = "thread text size font bigger larger smaller small large normal zoom reading words answer reply prose type letters accessibility";
/// How a change shows its two versions (`diff_view`): the row stands after the rows about how a Thread sets its lines, whose last words are about a diff too. The pane of the changes has a switch
/// for the same key; a press on either is written to the file and the other follows.
pub(in crate::settings_ui) const DIFF_VIEW: &str = tr_const!("Diff view");
pub(in crate::settings_ui) const DIFF_VIEW_ABOUT: &str = tr_const!("Unified: the old and the new lines one under the other. Split: side by side.");
pub(in crate::settings_ui) const DIFF_VIEW_WORDS: &str = "diff view unified split side by side one under the other changes change patch hunk compare versions old new lines files review";
/// Whether the empty field of a Thread offers the grey prediction of the next message (`suggest_next`): a switch that stands after `Diff view`, with the rows about what a Thread shows and how.
pub(in crate::settings_ui) const SUGGEST_NEXT: &str = tr_const!("Suggest next message");
pub(in crate::settings_ui) const SUGGEST_NEXT_ABOUT: &str = tr_const!("When a turn ends, the empty field shows in gray what you may write next. Tab takes it.");
pub(in crate::settings_ui) const SUGGEST_NEXT_WORDS: &str =
    "suggest suggestion suggestions next message prediction predict ghost grey gray text autocomplete complete tab field follow up thread chat";
/// Which of the two cards at the top of a Thread are drawn while an answer is read (`sticky_prompt`, `sticky_todos`): two switches that stand after `Suggest next message`, one for each card.
pub(in crate::settings_ui) const STICKY_PROMPT: &str = tr_const!("Pin message");
pub(in crate::settings_ui) const STICKY_PROMPT_ABOUT: &str = tr_const!("While you read an answer, a card at the top shows the message it answers.");
pub(in crate::settings_ui) const STICKY_PROMPT_WORDS: &str = "pin pinned sticky message question card top header thread chat answer reading scroll stays";
pub(in crate::settings_ui) const STICKY_TODOS: &str = tr_const!("Pin to-dos");
pub(in crate::settings_ui) const STICKY_TODOS_ABOUT: &str = tr_const!("The agent's to-dos stay at the top of the Thread while you read.");
pub(in crate::settings_ui) const STICKY_TODOS_WORDS: &str = "pin pinned sticky todos to-dos tasks plan list drawer card top header thread chat progress checklist stays";
/// The card of the windows that the agent looks at while it works with a computer (`computer_card`): one switch after the two cards that stick to the top. The row says where the card stands and that off
/// leaves it out; that the pictures are the agent's own is told in the file's template and in the reference, where a line has room for it.
pub(in crate::settings_ui) const COMPUTER_CARD: &str = tr_const!("Computer windows");
pub(in crate::settings_ui) const COMPUTER_CARD_ABOUT: &str = tr_const!("While the agent uses the computer, a card at the top right shows each window it sees.");
pub(in crate::settings_ui) const COMPUTER_CARD_WORDS: &str = "computer use screen screenshot picture pictures window windows card agent looks sees preview thread chat top right";
/// The spell check of the field of a Thread (`spell_check`): one switch after the status bar. The row says what is drawn and where the right word is; that the dictionary is the system's, that a word of code
/// or a name is left alone and that nothing is sent is told in the file's template and in the reference, where a line has room for it.
pub(in crate::settings_ui) const SPELL_CHECK: &str = tr_const!("Check spelling");
pub(in crate::settings_ui) const SPELL_CHECK_ABOUT: &str = tr_const!("A wavy line under words the system's dictionary does not know. Right-click for fixes.");
pub(in crate::settings_ui) const SPELL_CHECK_WORDS: &str = "spell spelling check checker typo typos misspelled misspelling mistake mistakes dictionary underline wavy squiggle correct words field message thread chat";
/// The row of the search of what was said in the Threads (find anything): the one search finds a message by its words, out of an index that is
/// one file in Cursio's data folder. The row says who can read it, that it stays here and what off does (his A1013d: not what the search finds, which the title says, and not where the file lies).
pub(in crate::settings_ui) const SEARCH_THREADS: &str = tr_const!("Search Threads");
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
pub(in crate::settings_ui) const RETRY_TURNS: &str = tr_const!("Retry failed turns");
pub(in crate::settings_ui) const RETRY_TURNS_ABOUT: &str = tr_const!("A turn the service failed before the agent began is sent again, up to 3 times.");
pub(in crate::settings_ui) const RETRY_TURNS_WORDS: &str =
    "retry retries again resend try failed failure fails server service overloaded connection network dropped timed out wait turn thread chat automatic";
pub(in crate::settings_ui) const LET_SLEEP: &str = tr_const!("Idle tabs sleep");
pub(in crate::settings_ui) const LET_SLEEP_ABOUT: &str = tr_const!("An idle Thread lets go of its program to save memory; your next message wakes it.");
pub(in crate::settings_ui) const LET_SLEEP_WORDS: &str = "sleep asleep idle quiet memory ram wake agent thread tab tabs many crowd helper finished let go save off minutes";
pub(in crate::settings_ui) const RESUME_AGENTS: &str = tr_const!("Resume agents");
pub(in crate::settings_ui) const RESUME_AGENTS_ABOUT: &str = tr_const!("Starts each agent back in its session when Cursio reopens.");
pub(in crate::settings_ui) const RESUME_AGENTS_WORDS: &str = "resume restore restart session carry on continue reboot crash last";
/// What the row `Press Return for me when I update an agent` says (`agent_update_return`; it stood on the About page, which is for the facts of this install, until b4532): what `Open in Terminal` (the way
/// of an update that needs the person) does with the line it types, what the switch adds, and where. The agents' own Update is not Cursio's download, so the row is never dimmed with the look for updates.
pub(in crate::settings_ui) const AGENT_RETURN_TITLE: &str = tr_const!("Run update lines");
pub(in crate::settings_ui) const AGENT_RETURN_DETAIL: &str = tr_const!("Cursio presses Return after typing an agent's update line, in that tab only.");
pub(in crate::settings_ui) const AGENT_RETURN_WORDS: &str =
    "update agent agents return enter press run line tab terminal automatic automatically newer version type typed switch";
/// The row that offers to compact a Thread that went quiet (`offer_compact`, b2837): its title, the line under it and the words that find it.
pub(in crate::settings_ui) const OFFER_COMPACT: &str = tr_const!("Offer to compact");
pub(in crate::settings_ui) const OFFER_COMPACT_ABOUT: &str = tr_const!("A quiet Thread that holds a lot offers to compact; nothing is sent till you press it.");
pub(in crate::settings_ui) const OFFER_COMPACT_WORDS: &str =
    "offer compact compaction summarize summary shrink context window full large long idle quiet thread conversation tokens cost cache expired command ask card";
/// The row that starts OpenCode, omp and Pi inside a fence on a Mac (`fence_agents`, b1702): its title, the line under it and the words that find it. The title names the three agents,
/// because they are the ones that have no fence of their own; the line says what is let through and that the network is not touched, which is what a person has to know before turning it on.
pub(in crate::settings_ui) const FENCE_AGENTS: &str = tr_const!("Fence agents");
pub(in crate::settings_ui) const FENCE_AGENTS_ABOUT: &str = tr_const!("OpenCode, omp and Pi write only in the project and temp folders; the network stays open.");
pub(in crate::settings_ui) const FENCE_AGENTS_WORDS: &str =
    "fence sandbox seatbelt sandbox-exec opencode omp pi oh-my-pi write files folder limit contain protect full safe permission start mac ssh network";
/// Whether a reply draws the visuals that an agent wrote (`draw_visuals`): the row says what it is and that what it draws has no network.
pub(in crate::settings_ui) const DRAW_VISUALS: &str = tr_const!("Draw visuals");
pub(in crate::settings_ui) const DRAW_VISUALS_ABOUT: &str = tr_const!("A chart, mockup or demo an agent draws in a reply is shown in place, with no network.");
pub(in crate::settings_ui) const DRAW_VISUALS_WORDS: &str = "visual visuals draw drawn drawing chart charts graph diagram mockup demo html picture reply replies agent thread chat inline web view network sandbox";
/// Whether the empty Thread has a quiet line of tips under its field (`show_tips`, b3395): the row says what it is and what off does.
pub(in crate::settings_ui) const SHOW_TIPS: &str = tr_const!("Show tips");
pub(in crate::settings_ui) const SHOW_TIPS_ABOUT: &str = tr_const!("One quiet line of tips under the field of an empty Thread.");
pub(in crate::settings_ui) const SHOW_TIPS_WORDS: &str = "tips tip hint hints line empty new thread chat field rotate rotating changing quiet suggestion suggestions help learn under screen cross dismiss";
/// Whether a Thread that is started where no project is works in a folder made for it (`scratch_threads`, b3799): the row says what it is and what off does. It stands after the tips, the other row about a new Thread.
pub(in crate::settings_ui) const SCRATCH_THREADS: &str = tr_const!("Scratch folder");
pub(in crate::settings_ui) const SCRATCH_THREADS_ABOUT: &str = tr_const!("A Thread started with no project works in a folder made for it, not in your home.");
pub(in crate::settings_ui) const SCRATCH_THREADS_WORDS: &str = "scratch thread threads folder folders own project projects home no start started new made temporary turn into project files agent writes";
/// Whether a Thread has its status bar in the foot line under the field (`show_status_bar`, b3559): where it works and where the work will run.
pub(in crate::settings_ui) const SHOW_STATUS_BAR: &str = tr_const!("Status bar");
pub(in crate::settings_ui) const SHOW_STATUS_BAR_ABOUT: &str = tr_const!("Where the Thread works and runs: the folder, the branch and the computer.");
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
/// row reads it and set beside what an empty file says, so the rule follows a default that moves. The rows that stand above the fold, in the
/// card for every agent (`tell_agents`, `agents_name_tabs`, `remote_control`, the agents that start helpers, the person's own instructions), are
/// not asked: they are never behind a line. The form for an agent of your own has no state, and the limits
/// of the checkpoints (a row of two values) are set in the file only, which is why a limit that was moved is a reason to open the fold: nothing else
/// on the page says it.
pub(in crate::settings_ui) fn more_is_set(config: &Config) -> bool {
    let start = Config::default();
    !config.agent_programs.is_empty()
        || !config.agents.is_empty()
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
        || config.agents_may_focus != start.agents_may_focus
        || config.orchestration.helpers_open != start.orchestration.helpers_open
        || config.orchestration.helpers_close != start.orchestration.helpers_close
        || config.orchestration.max_depth != start.orchestration.max_depth
        || config.orchestration.max_children != start.orchestration.max_children
        || config.max_working_threads() != start.max_working_threads()
}

/// Whether the row of `More` that a project may say for itself (the checkpoints' switch) reads otherwise in the folder that `This project`
/// shows than it does in the general settings: the project's own reason for the fold to be open (`SettingsView::project_groups`), as
/// `more_is_set` is the general one. A project that says nothing, or says what the general settings say, is no reason: the row would be
/// the one that the page shows in All projects.
pub(in crate::settings_ui) fn more_differs_here(here: &View, general: &View) -> bool {
    here.is_set(Key::Checkpoints) && here.checkpoints_in_chats() != general.checkpoints_in_chats()
}

impl SettingsView {
    /// One row of the fold, in the calm shape: its name, the one line under it and its control.
    fn fold_row(&self, name: &'static str, about: &'static str, words: &'static str, control: impl IntoElement + 'static) -> Item {
        self.calm_row(calm::Row::new(name).hint(about).words(words), control)
    }

    /// The fold: the page's group of advanced settings, called More. It is one card of rows cut into parts by their titles: the helpers and the lines of the note (`teach_rows`), Undo, what a Thread shows,
    /// the messages a person sends, how sessions live, and the agents of the person's own. A row that hangs on a switch is not drawn while the switch is off (`calm::dependents`).
    pub(in crate::settings_ui) fn agents_more(&self, window: &Window, teach: Vec<Item>, cx: &mut Context<Self>) -> Item {
        let config = &self.config;
        let theme = self.theme;
        let mut inside: Vec<Item> = teach;
        // Undo: the checkpoints that take back a whole turn (`checkpoints_page`); the section's own heading is the part's title.
        inside.push(calm::part_title(tr!(UNDO_PART), &theme));
        inside.extend(self.checkpoint_items(cx));
        // What a Thread shows of the agent's work, in ONE choice (his A1163d: `Show thinking`, `Calls in a Thread` and `Hide calls` were one fact in three rows): whether the Thread has a row for what the
        // agent thought and for its calls. The words go from the least shown to the most. A press writes the one key and takes the two older ones out of the file; the Reset is the row's own (the weighing of a
        // pick gives none to one that takes a key out), there while any of the three keys is not as a file that says nothing reads, and it takes the three out.
        inside.push(calm::part_title(tr!(THREAD_PART), &theme));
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
        inside.push(self.calm_says(tr!(THREAD_SHOWS), Some(SharedString::from(thread_shows_says(config.thread_shows()))), THREAD_SHOWS_WORDS, shows));
        // How the lines of a Thread are set: how wide the column is, whether the long lines of code wrap, how big the agent's words are and how a change shows its two versions (the pane of the changes has a
        // switch for the same key; a press on either is written to the file and the other follows).
        let thread_width = self.segments(
            "settings-thread-width",
            &[(tr!("Narrow"), ThreadWidth::Narrow), (tr!("Normal"), ThreadWidth::Normal), (tr!("Wide"), ThreadWidth::Wide)],
            config.thread_width(),
            Pick::ThreadWidth,
            cx,
        );
        inside.push(self.fold_row(tr!(THREAD_WIDTH), tr!(THREAD_WIDTH_ABOUT), THREAD_WIDTH_WORDS, thread_width));
        let wrap_code = self.switch("settings-wrap-code", config.wrap_code(), Pick::WrapCode, cx);
        inside.push(self.fold_row(tr!(WRAP_CODE), tr!(WRAP_CODE_ABOUT), WRAP_CODE_WORDS, wrap_code));
        let thread_text = self.segments(
            "settings-thread-text",
            &[(tr!("Small"), ThreadText::Small), (tr!("Normal"), ThreadText::Normal), (tr!("Large"), ThreadText::Large)],
            config.thread_text(),
            Pick::ThreadText,
            cx,
        );
        inside.push(self.fold_row(tr!(THREAD_TEXT), tr!(THREAD_TEXT_ABOUT), THREAD_TEXT_WORDS, thread_text));
        let diff_view = self.segments(
            "settings-diff-view",
            &[(tr!("Unified"), DiffView::Unified), (tr!("Split"), DiffView::Split)],
            config.diff_view,
            Pick::DiffView,
            cx,
        );
        inside.push(self.fold_row(tr!(DIFF_VIEW), tr!(DIFF_VIEW_ABOUT), DIFF_VIEW_WORDS, diff_view));
        // The card at the top right of a Thread that shows the windows the agent looks at while it works with a computer, the status bar in the foot line under the field (where it works and where the work will
        // run), the quiet line of tips under the field of an empty Thread, and what a reply draws of what an agent wrote as a visual (off, the block stays code).
        let computer_card = self.switch("settings-computer-card", config.computer_card(), Pick::ComputerCard, cx);
        inside.push(self.fold_row(tr!(COMPUTER_CARD), tr!(COMPUTER_CARD_ABOUT), COMPUTER_CARD_WORDS, computer_card));
        let show_status_bar = self.switch("settings-show-status-bar", config.show_status_bar, Pick::ShowStatusBar, cx);
        inside.push(self.fold_row(tr!(SHOW_STATUS_BAR), tr!(SHOW_STATUS_BAR_ABOUT), SHOW_STATUS_BAR_WORDS, show_status_bar));
        let show_tips = self.switch("settings-show-tips", config.show_tips, Pick::ShowTips, cx);
        inside.push(self.fold_row(tr!(SHOW_TIPS), tr!(SHOW_TIPS_ABOUT), SHOW_TIPS_WORDS, show_tips));
        let draw_visuals = self.switch("settings-draw-visuals", config.draw_visuals, Pick::DrawVisuals, cx);
        inside.push(self.fold_row(tr!(DRAW_VISUALS), tr!(DRAW_VISUALS_ABOUT), DRAW_VISUALS_WORDS, draw_visuals));
        // The words of the two asks of the Changes view that are put on the agent's line (`[prompts]`), in the person's own words, the same kind of text as the instructions above the fold.
        inside.push(Item::Block {
            label: tr!(crate::settings_ui::ask_words::ASK_WORDS),
            #[cfg(test)]
            words: crate::settings_ui::ask_words::ASK_WORDS_WORDS,
            body: self.ask_words_block(window, cx).into_any_element(),
        });
        // The keys of the field of a Thread: which key sends, what it does while the agent works, what Send now does to a message that waits, the grey guess of the next message, the two cards that stick to the top
        // while an answer is read, and the spell check.
        inside.push(calm::part_title(tr!(MESSAGES_PART), &theme));
        let send_with = self.segments(
            "settings-send-with",
            &[(chord_or(tr!("Return"), "enter"), SendWith::Return), (chord_or(tr!("Command-Return"), "ctrl-enter"), SendWith::CommandReturn)],
            config.send_with(),
            Pick::SendWith,
            cx,
        );
        inside.push(self.calm_says(tr!(SEND_WITH), Some(SharedString::from(send_with_about())), SEND_WITH_WORDS, send_with));
        let send_while_working = self.segments(
            "settings-send-while-working",
            &[(tr!("Queue"), SendWhileWorking::Queue), (tr!("Steer"), SendWhileWorking::Steer)],
            config.send_while_working(),
            Pick::SendWhileWorking,
            cx,
        );
        inside.push(self.fold_row(tr!(SEND_WHILE_WORKING), tr!(SEND_WHILE_WORKING_ABOUT), SEND_WHILE_WORKING_WORDS, send_while_working));
        let queue_send_now = self.segments(
            "settings-queue-send-now",
            &[(tr!("Stop and send"), QueueSendNow::Interrupt), (tr!("Steer"), QueueSendNow::Steer)],
            config.queue_send_now(),
            Pick::QueueSendNow,
            cx,
        );
        inside.push(self.fold_row(tr!(QUEUE_SEND_NOW), tr!(QUEUE_SEND_NOW_ABOUT), QUEUE_SEND_NOW_WORDS, queue_send_now));
        let suggest_next = self.switch("settings-suggest-next", config.suggest_next(), Pick::SuggestNext, cx);
        inside.push(self.fold_row(tr!(SUGGEST_NEXT), tr!(SUGGEST_NEXT_ABOUT), SUGGEST_NEXT_WORDS, suggest_next));
        let sticky_prompt = self.switch("settings-sticky-prompt", config.sticky_prompt(), Pick::StickyPrompt, cx);
        inside.push(self.fold_row(tr!(STICKY_PROMPT), tr!(STICKY_PROMPT_ABOUT), STICKY_PROMPT_WORDS, sticky_prompt));
        let sticky_todos = self.switch("settings-sticky-todos", config.sticky_todos(), Pick::StickyTodos, cx);
        inside.push(self.fold_row(tr!(STICKY_TODOS), tr!(STICKY_TODOS_ABOUT), STICKY_TODOS_WORDS, sticky_todos));
        let spell_check = self.switch("settings-spell-check", config.spell_check(), Pick::SpellCheck, cx);
        inside.push(self.fold_row(tr!(SPELL_CHECK), tr!(SPELL_CHECK_ABOUT), SPELL_CHECK_WORDS, spell_check));
        // How a session lives: whether a failed turn is sent again, whether an idle one lets go of its program, what goes along when a Thread goes on with another agent, where a Thread with no project works, the
        // offer to compact a quiet Thread, the restart, what an agent's own `Update` does after it has typed the line, the fence of the three agents that have none, and the index that the one search finds a message by.
        inside.push(calm::part_title(tr!(SESSIONS_PART), &theme));
        let retry_turns = self.switch("settings-retry-turns", config.retry_failed_turns(), Pick::RetryTurns, cx);
        inside.push(self.fold_row(tr!(RETRY_TURNS), tr!(RETRY_TURNS_ABOUT), RETRY_TURNS_WORDS, retry_turns));
        let let_sleep = self.segments(
            "settings-thread-sleep",
            &[(tr!("Off"), ThreadSleep::Off), (tr!("After 10 minutes"), ThreadSleep::After10), (tr!("After 30 minutes"), ThreadSleep::After30)],
            config.thread_sleep(),
            Pick::ThreadSleep,
            cx,
        );
        inside.push(self.fold_row(tr!(LET_SLEEP), tr!(LET_SLEEP_ABOUT), LET_SLEEP_WORDS, let_sleep));
        let switch_carries = self.segments(
            "settings-switch-carries",
            &[(tr!("Everything"), SwitchCarries::Everything), (tr!("Summary"), SwitchCarries::Summary), (tr!("Plan"), SwitchCarries::Plan)],
            config.switch_carries(),
            Pick::SwitchCarries,
            cx,
        );
        inside.push(words_named(self.fold_row(tr!(SWITCH_CARRIES), tr!(SWITCH_CARRIES_ABOUT), SWITCH_CARRIES_WORDS, switch_carries), "settings-words-switch-carries"));
        let scratch_threads = self.switch("settings-scratch-threads", config.scratch_threads(), Pick::ScratchThreads, cx);
        inside.push(self.fold_row(tr!(SCRATCH_THREADS), tr!(SCRATCH_THREADS_ABOUT), SCRATCH_THREADS_WORDS, scratch_threads));
        let offer_compact = self.switch("settings-offer-compact", config.offer_compact, Pick::OfferCompact, cx);
        inside.push(self.fold_row(tr!(OFFER_COMPACT), tr!(OFFER_COMPACT_ABOUT), OFFER_COMPACT_WORDS, offer_compact));
        let resume_agents = self.switch("resume-agents", config.resume_agents(), Pick::ResumeAgents, cx);
        inside.push(self.fold_row(tr!(RESUME_AGENTS), tr!(RESUME_AGENTS_ABOUT), RESUME_AGENTS_WORDS, resume_agents));
        let press = self.switch("settings-agent-update-return", config.agent_update_return(), Pick::AgentUpdateReturn, cx);
        inside.push(self.fold_row(tr!(AGENT_RETURN_TITLE), tr!(AGENT_RETURN_DETAIL), AGENT_RETURN_WORDS, press));
        let fence_agents = self.switch("settings-fence-agents", config.fence_agents, Pick::FenceAgents, cx);
        inside.push(self.fold_row(tr!(FENCE_AGENTS), tr!(FENCE_AGENTS_ABOUT), FENCE_AGENTS_WORDS, fence_agents));
        // The words said in the Threads, which the one search finds a message by: an index on the disk, kept apart from the checkpoints'.
        let search_threads = self.switch("search-threads", config.search_threads(), Pick::SearchThreads, cx);
        inside.push(words_named(self.calm_says(tr!(SEARCH_THREADS), Some(SharedString::from(search_threads_about())), SEARCH_THREADS_WORDS, search_threads), "settings-words-search-threads"));
        // The agents of the person's own: the form of one, the programs that are followed, the ones the palette starts, the profiles and the finder (the two cards that stood under the group above the fold), the line that
        // says the agents on another computer are set up there, the way in to every agent at once and the way out of every agent at once, which stands last: it undoes what the rows above and the page's Set up did, and
        // the question each asks is its own sheet (`bring_in_sheet.rs`, `leave.rs`).
        inside.push(calm::part_title(tr!(YOURS_PART), &theme));
        inside.push(Item::Block { label: tr!(ADD_AGENT), #[cfg(test)] words: ADD_AGENT_WORDS, body: self.catalogue_form(window, cx).into_any_element() });
        inside.push(Item::Block { label: tr!(PROGRAMS), #[cfg(test)] words: PROGRAMS_WORDS, body: self.programs(window, cx).into_any_element() });
        inside.push(Item::Block { label: tr!(PALETTE_AGENTS), #[cfg(test)] words: PALETTE_AGENTS_WORDS, body: self.palette_agents(window, cx).into_any_element() });
        inside.push(Item::Block { label: tr!(profiles_card::PROFILES), #[cfg(test)] words: profiles_card::PROFILES_WORDS, body: self.profiles_card(window, cx).into_any_element() });
        inside.push(Item::Block { label: tr!(find::FIND_AGENT), #[cfg(test)] words: find::FIND_AGENT_WORDS, body: self.find_card(window, cx).into_any_element() });
        // Where the config names another computer, the agents on it are set up there: said once for all of them.
        if !self.config.machines.is_empty() {
            inside.push(Item::Block { label: "", #[cfg(test)] words: "", body: self.agent_page_computers_line(cx) });
        }
        inside.push(self.bring_in_row(cx));
        inside.push(self.leave_agents_row(cx));
        self.calm_more(calm::MoreFold { id: ADVANCED_AGENTS }, inside, cx)
    }

    /// The fold is open, as a search that went to a row in it leaves it, and as a form that is typed in is: what is typed in a shut fold is
    /// not on the screen.
    pub(in crate::settings_ui) fn open_more(&mut self) {
        self.expanded_advanced.insert(ADVANCED_AGENTS);
    }
}

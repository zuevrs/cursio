//! The kit's rules for the settings window (`build169_settings_kit_select`, k3). The pages of the settings are made of one kit (a switch, a
//! track, a select, a stepper, a picture tile, a key well) and of what a page drew for itself; the items of the form take the second away
//! one page at a time, and these three rules read the sources and what the pages build, so that the next row does not bring it back. Each
//! has a table of what stands today with its reason, and every table only shrinks: a line that says more than there is fails, and so does
//! what is not in it.
//!
//! 1. A choice is made by one of the kit's controls. A `Button::new`, a `widgets::chip` or a `controls::chip` in `src/settings_ui/` is a
//!    fifth way: each file may have as many as `CHOICE_LOOKS` says (an action that is drawn as a chip is in it too, so that the line is
//!    one a person looks at once), and `PRIMARY_SITES` does the same for a Primary button that does not wait for its form to be ready.
//! 2. A page is cards, and a card is two to eight rows under a head: every card after a page's first has a head and no card has fewer than
//!    two rows or more than eight, outside `LATER_CARDS` (`window_tests/kit_rules.rs` builds each page and reads it by `cards_of`).
//! 3. The kinds of control at rest on the eight pages that do not depend on what is installed (`KINDS_AT_REST`, read by
//!    `window_tests/kit_rules.rs`): no track of four words or more (`controls::SELECT_FROM`: it is a select), and no more rows that lay out
//!    chips or tiles of their own than the table says. A Primary button that stands at rest is one, in `PRIMARY_SITES`.
//!
//! The reading of the sources is a grep like `accent_rules`: lines of the program (not its `mod tests`, not a comment) are counted, a file
//! that is not in a table has none, and the files of tests are not read.

use crate::accent_rules::program_lines;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Where a chip is drawn in the settings: file, how many `Button::new`, `widgets::chip` and `controls::chip` the program has in it, and
/// why. THE TABLE ONLY SHRINKS. A new chip that is a choice is a select (`controls::select`), a track, a stepper, a picture tile or a key
/// well; one that is an action is a button (`widgets::button`).
pub(crate) const CHOICE_LOOKS: &[(&str, usize, &str)] = &[
    ("src/settings_ui.rs", 1, "the strip of the pages in a narrow window: a chip for each page, the lit one selected (a way to a page, not a setting)"),
    // Mended to the new fact (the agents settings pack, `Models in the list`): an agent's page lists the models the agent offered, one chip each, lit while the model is in the lists of models; the kit has no
    // control for a choice of many, so the chip that a press turns on and off is the one line of the file that draws it.
    ("src/settings_ui/agent_page/texts.rs", 1, "the models an agent listed, a chip each, lit while the model is in the lists of models (the kit has no control for a pick of many)"),
    ("src/settings_ui/browser_card.rs", 1, "the browsers that were found, a chip each with the chosen one lit (the Tools page's own item takes it out)"),
    ("src/settings_ui/computers.rs", 10, "chips that are acts or a pick on the Computers page: Reconnect now, Roll back, Try again, Open, the offers of a far folder, Go on and Cancel of a move, Details, and the ssh hosts"),
    // Mended in r206 to the new fact: build172 took the Library's raw chip away (it has ONE chip now, the kind of a new entry), and brought the Customize sheet's own two (next row).
    ("src/settings_ui/customize.rs", 2, "the sheet's own: the chip that opens the menu of places (an act) and the pill of each kind of what is customized, the lit one chosen (a filter of the list, not a setting)"),
    ("src/settings_ui/library_page.rs", 1, "the kind of a new entry (Prompt, Skill, MCP server) as text chips with no track (the Library's own item)"),
    ("src/settings_ui/roots.rs", 1, "the folders offered to add (`~/Projects`): a suggestion chip is an act, and it wears the chip so that it is not read as a word"),
    // build171 (f1): the form's drawing moved to `schedule_form/view.rs`. The agent chips (one raw `Button` with the agent's mark), the pills of a command's examples (one raw
    // `Button`) and the projects of Where (one `widgets::chip` for each, lit when chosen) stay; the time pills are gone (f2 chooses the time by kind), and `Choose…` is a button.
    ("src/settings_ui/schedule_form/view.rs", 3, "the form's agent chips and the command pills, one raw `Button` each, and the projects of Where as chips (the Automation form's own item takes them out)"),
    ("src/settings_ui/small_job_model.rs", 1, "the models offered for the small jobs, a chip each with the chosen one lit"),
    ("src/settings_ui/terminal_page.rs", 1, "the font families, eight chips that wrap (the Terminal page's own item takes them out)"),
];

/// Where a Primary button is drawn that does not wait for its form to be ready (the commit of a form is `if ready { Primary } else
/// { Secondary }` and is not counted): file, how many, and when it is on the screen. The reason of a line that stands at REST on a page
/// begins `at rest:`, and only one line may. THE TABLE ONLY SHRINKS.
pub(crate) const PRIMARY_SITES: &[(&str, usize, &str)] = &[
    ("src/settings_ui.rs", 1, "when macOS has not been asked: Allow for the microphone and speech (the Dictation page)"),
    ("src/settings_ui/catalogue_page/account_row.rs", 1, "while the form is open: Add of the account form of an agent"),
    ("src/settings_ui/keyboard_page.rs", 1, "while a preset is picked: Apply of a preset of keys"),
    // MENDED to the new fact (b4685): the sheet of `Take Cursio out of all my agents` has one button that does the work, and it is a Primary because what it takes out is only what Cursio wrote and
    // `Set up` puts it back; the sheet of the Mac, whose button ends the panes, is drawn by `controls::destructive_button` and is not one.
    ("src/settings_ui/leave.rs", 1, "while the sheet that takes Cursio out of all the agents asks: its button Take Cursio out, until it is pressed"),
    ("src/settings_ui/library_page.rs", 1, "while a change is looked at: Apply of the Library"),
    ("src/settings_ui/plugins_get.rs", 1, "while the Plugins page is open: Install of a plugin from a line, dim until something is typed"),
    ("src/settings_ui/plugins_page.rs", 2, "while it is asked: Turn on and Remove, the two confirm steps of a plugin (Remove is the card that says what taking a plugin away means; the row's own button stays Quiet)"),
    ("src/settings_ui/schedule_form/view.rs", 1, "at rest: New automation, the one Primary button that stands at rest on any page (the list of Automations; build171 moved it here with the form's drawing)"),
    // MENDED to the new fact (the Updates page): the row of Cursio is on its own page now, and the lines are written one to a place so that this table counts both.
    ("src/settings_ui/updates_page.rs", 2, "while a newer version is out: Update of the row of Cursio on the Updates page until the file is whole, and then the file's Show in Finder (never both)"),
];

/// The kinds of control at rest on Appearance, Notifications, Keyboard, Dictation, Projects, Terminal, Rail and About, as the settings start
/// (`Config::default()`): what it is, how many today, and why it stays. THE TABLE ONLY SHRINKS.
pub(crate) const KINDS_AT_REST: &[(&str, usize, &str)] = &[
    (TRACK_OF_FOUR, 0, "a track of four words or more is a select (`choices` makes it one): there were eight rows of 255 to 376 points"),
    (CHIP_ROWS, 1, "the two cards of the interface style, which go onto a second line where the room ends (Light and Dark are a select each since build170 p1)"),
];

/// The names of the kinds in `KINDS_AT_REST`, which the measure in `window_tests/kit_rules.rs` counts by.
pub(crate) const TRACK_OF_FOUR: &str = "tracks of four words or more";
pub(crate) const CHIP_ROWS: &str = "rows that lay out chips or tiles of their own";

/// The cards that are not two to eight rows under a head, as the pages build them at the default settings (`cards_of`): page, the head of
/// the card (`first` for the first card of a page, which has none, `no head, from TITLE` for another that has none, named by the title of its
/// first row, and `fold ID` for a fold that holds rows), how many rows it has, and why. THE TABLE ONLY SHRINKS: the card that is mended is taken
/// out, and a card that has another count is a new fault (the lists of keys of the Shortcuts page are not cards: the window test leaves them out). Written from the pages as `window_tests/kit_rules.rs` builds them (2026-11-07).
pub(crate) const LATER_CARDS: &[(&str, &str, usize, &str)] = &[
    // Taken out (b3521): the act at the end of the page is the second row of a card under the head `Import` now, with `Import theme` before it, so the card is mended.
    // Mended to the new fact (the stacked batch of the wave, 2026-11-23, the tables of f516): the card `Window style` has ten rows at the default settings on a Mac: the seven that it has on main (Interface style, Buttons, the
    // scheme editor, Empty Thread background, Text contrast, Tint with theme and Text smoothing) and Glass amount, Reduce motion and Diff colours of the Settings look pack. It is the first card of the Appearance page that runs over
    // eight; it is to be cut into two cards when the page is looked at, and the exception says so until then.
    // The Panes pack (b3484) put `Pane head` after `Diff colours`, in the same card: eleven rows, 10 -> 11.
    // Mended to the new fact (the stack of 2026-11-24, rule 8): the Look pack c put `Pane glass` before `Text contrast` and the Settings pack b put `Animation style` after `Reduce motion`, both in the same card: thirteen rows, 11 -> 13.
    // The count is a Mac's: `Text smoothing` is a row of a Mac's page only (`terminal_page.rs`: another system has no such setting and no row), so the card has thirteen rows on Windows and the same table says so there.
    // Mended to the new fact (the block `Color schemes`, `theme_pair.rs`, rule 8): the strip of looks that was a row of this card, after `Buttons` (b3478), is a block of its own now, with a heading and a strip for each mode, so the card is back to thirteen rows on a Mac.
    // Mended to the new fact (his A1163d, the row `Reduce motion` is gone: `Animation style` is the one row of motion, and the file's `reduce_motion` is read as it was): one row fewer, 13 -> 12 on a Mac.
    // Mended to the new fact (the row `Toolbar`, `chrome`): `Toolbar` and `Pane head` are the card `Toolbar and pane heads` now, so the card has one row fewer than it had before the toolbar's row came (twelve), 12 -> 11 on a Mac.
    ("Appearance", "Window style", if cfg!(target_os = "macos") { 11 } else { 10 }, "eleven rows of the look under one head on a Mac, ten where there is no `Text smoothing`: the Settings look pack added three to the seven, the Panes pack one, the Look pack c one and Animation style one, Reduce motion went into Animation style, and the toolbar and the pane head have a card of their own; the page is to be cut into two cards"),
    // Mended to the new fact (the stack of 2026-11-24, rule 8): the card `Tab list` had seven rows on main; the Keys pack d added `Switch tabs with the wheel` (b1850 B3) and the Sidebar pack a added `Sidebar text size`
    // (b3485), and the Settings pack `Project order` (`project_order`) one more: ten, two over the cap of eight. It is to be cut into two cards with the rest of the page, and the exception says so until then.
    // Mended to the new fact (`Show back and forward buttons`, key `nav_buttons`, b4145): the switch of the capsule of Back and Forward is one more row of this card, after `Switch tabs with the wheel`, 10 -> 11.
    // Mended to the new fact (his A1144d, `pack_top_bar_like_rex_1127`, rule 8): `Bar when the list is away` is drawn only while the tabs are in a list at the side (`terminal_page::chrome_away_applies`), and the window
    // of a test has them along the top (`Config::default()`), so the card that the test reads has ten rows, 11 -> 10; a window whose tabs are at the side still has eleven.
    // Mended to the new fact (his A1163d, `fix_settings_tabs_row_is_tab_position_1129`, rule 8): the row `Tab position` is the one place the tabs stand and is the second row of the first card, under `Theme`, where the row `Tabs` stood,
    // so this card has one row fewer, 10 -> 9; a window whose tabs are at the side had ten.
    // Mended to the new fact (his A1163d, `settings_dups`, rule 8): the row `Bar when the list is away` is gone, the list put away is the one row `Tab list`, so a window whose tabs are at the side has nine too and the count is nine in every window.
    ("Appearance", "Tab list", 9, "nine rows about the list of tabs under one head: six on main, the wheel of the Keys pack d, the text size of the Sidebar pack a, the order of the projects of the Settings pack and the switch of the capsule of Back and Forward; the page is to be cut into cards"),
    // Mended to the new fact (the stack of 2026-11-24, rule 8): the card `Startup` of General had six rows on main; `Show window on launch`, `Use trackpad gestures` and the Settings pack b's `App icon artwork` (b3491) are
    // three more under the same head: nine, one over the cap of eight. It is to be cut into two cards with the rest of the page, and the exception says so until then.
    ("General", "Startup", 9, "nine rows about how the app starts and what it keeps awake under one head: six on main and three of the packs of the wave; the page is to be cut into cards"),
    // Mended to the new fact (b2336): the row `Stay quiet in a Focus` is the first of the rows under the grid (the tone is the grid's Sound column, which has no master of its own, so its Focus stands under the grid and
    // not with the switches of the banners and the badge), one more row of this card, 8 -> 9, and `Bell` is no longer its first.
    // Mended to the new fact (b2780): the row `Warn when a limit is near` (the earlier line of a limit in the Thread, key `limit_near`) is one more of the rows under the grid, 9 -> 10.
    // Mended to the new fact (his A1163d): the row `Visual bell` came from the Terminal page to stand beside `Bell`, one more of the rows under the grid, 10 -> 11.
    ("Notifications", "no head, from Stay quiet in a Focus", 11, "the eleven rows under the grid of states have no word over them: the Notifications page's own item"),
    // Mended to the new fact (b3178): the row `Key sequence hints` stands under the prefix key, and the filter over both, so the card under `In the window` has three rows and is a card that is right: its line is out.
    // Mended to the new fact (b4004): the groups of keys that the table writes (`keymap::table::Group`) have no lines here, one for each by hand, whatever their length: each is a list of every key of the group, to scan and not
    // to count as a card, and `window_tests/kit_rules.rs` leaves them out by the table itself, so that a group that is added to it needs no line.
    // The new fact (the Quick Terminal, rule 8): its switch is the ninth row of `From any app` at the default settings, one over the cap of eight; the rows that come under it (`quick_terminal_rows.rs`) are drawn only
    // while the switch is on, so the default page has the one.
    ("Shortcuts", "From any app", 9, "nine rows about the keys that work from any app under one head: eight on main and the switch of the Quick Terminal, whose seven rows come under it only while it is on; the page is to be cut into cards"),
    ("Shortcuts", "no head, from Restore all defaults", 1, "the act after the last group of keys, alone and with no word over it: the Shortcuts page's own item"),
    // Mended to the new fact (b3361): the row `Reversed selection` is the second row of the card under `Selection`, which is a card that is right with two rows, so its line is out.
    // Mended to the new fact (agent_page_retire): the pointer row `Customize` that stood alone at the top of the Agents page is gone with the old list; the page's one door to Customize is
    // the button in the head of the page for every agent (`agents-customize`), which is no row of a card.
    // Mended to the new fact (design38_helpers_fold): the row `Helpers open` (where a helper opens: in a tab or beside its Manager) is one more row of this fold, 22 -> 23.
    // Mended to the new fact (b2780): the row `Ask before an old Thread` (the question before a cold resume of a Claude Code Thread, key `ask_before_cold_resume`) is one more row of this fold, 23 -> 24.
    // Mended to the new fact (b2753): the row `Threads working at once` (the most Threads that work at once on this computer, beside the cap on what one agent starts) is one more, 24 -> 25.
    // Mended to the new fact (b2783): the rows `Send a message with` and `While the agent works` are two more rows of this fold, 25 -> 27.
    // Mended to the new fact (b2782): the rows `Thread width` and `Wrap long lines` are two more rows of this fold, 27 -> 29.
    // Mended to the new fact (b2782): the row `Hide calls` is one more row of this fold, 29 -> 30.
    // Mended to the new fact (b2781): the row Close finished helpers sits in the teach rows of the fold, 30 -> 31.
    // Mended to the new fact (b2760): the row `Draw visuals in replies` (the switch of the visuals that a reply may draw, key `draw_visuals`) is one more row of this fold, 31 -> 32.
    // Mended to the new fact (b2837): the row `Offer to compact a quiet Thread` (the card over the field of a Thread that went quiet and is large, key `offer_compact`) is one more row of this fold, 32 -> 33.
    // Mended to the new fact: the row `Send now on a waiting message` (`queue_send_now`) stands after `While the agent works`, one more row of this fold, 33 -> 34.
    // Mended to the new fact (the row `Diff view`, key `diff_view`): unified or split, one more row of this fold after the rows about the lines of a Thread, 34 -> 35.
    // Mended to the new fact (the row `Suggest next message`, key `suggest_next`): the switch of the grey prediction in the empty field is one more row of this fold, after `Diff view`, 35 -> 36.
    // Mended to the new fact (the rows `Pin the message at the top` and `Pin the to-dos at the top`, keys `sticky_prompt` and `sticky_todos`): the two switches of the cards at the top of a Thread are two more rows of this fold, after `Suggest next message`, 36 -> 38.
    // Mended to the new fact (the row `Thread text size`, key `thread_text`): how big the agent's words are in a Thread is one more row of this fold, after `Wrap long lines`, 38 -> 39.
    // Mended to the new fact (b3395): the row `Show tips in a new Thread` (the switch of the quiet line of tips under the field of the empty Thread, key `show_tips`) is one more row of this fold, 39 -> 40.
    // Mended to the new fact (b3799): the row `Folder for a Thread with no project` (the switch of `scratch_threads`: a Thread that is started where no project is works in a folder made for it) is one more row of this fold, after `Show tips in a new Thread`, 40 -> 41.
    // Mended to the new fact (b3559): the row `Show the status bar in a Thread` (the switch of the chain that says where the Thread works and the chips of where it runs, key `show_status_bar`) is one more row of this fold, after `Folder for a Thread with no project`, 41 -> 42.
    // Mended to the new fact (the row `Show the windows the agent looks at`, key `computer_card`): the switch of the card of the windows that the agent looks at is one more row of this fold, after `Pin the to-dos at the top`, 42 -> 43.
    // Mended to the new fact (the card before an old Thread is out, and its row `Ask before an old Thread` with it, key `ask_before_cold_resume`): the fold loses that row, 43 -> 42.
    // Mended to the new fact (b1702): the row `Fence OpenCode, omp and Pi` (the switch of the Mac's fence for the three agents that have none of their own, key `fence_agents`) is one more row of this fold, after `Offer to compact a quiet Thread`, 42 -> 43.
    // Mended to the new fact (the row `Check spelling while typing`, key `spell_check`): the switch of the spell check of the field of a Thread is one more row of this fold, after `Show the status bar in a Thread`, 43 -> 44.
    // Mended to the new fact (his A1163d): the rows `Show thinking`, `Calls in a Thread` and `Hide calls` are one choice, `What a Thread shows`: the fold loses two rows, 44 -> 42.
    // Mended to the new fact (`Take Cursio out of all my agents`, b4685): the one row that takes Cursio out of every agent stands last in this fold, after the three forms, 42 -> 43. A card of its own would be a card of one row,
    // which the rule forbids, and it is no row of the list of agents above: it is done to all of them at once.
    // Mended to the new fact (b4532 A10, rule 8): `Press Return for me when I update an agent` came from About, where it stood alone among the facts of this install, to this fold after `Carry on agents after a restart`, next to the
    // agent's own Update, so the fold has one row more, 43 -> 44.
    // Mended to the new fact: the seven rows that hold for every agent (the note at the start of a session, the names of tabs, control of Cursio, agents that start agents, a tab to the front, where helpers open and
    // closing finished ones) left this fold for the card at the top of the page for every agent, 44 -> 37; that card is the first of its page and has eight rows.
    // Mended to the new fact: More is cut into parts by quiet titles (the helpers, the note's lines, Undo, a Thread, messages, sessions and the agents of the person's own), the rows that hang on a switch are not
    // drawn while it is off, and the row that stood twice is once, so the fold has 34 rows, 37 -> 34.
    ("Agents", "fold agents", 34, "the fold More holds the lines of the note, the caps of helpers, Undo, Threads, restarts, how many Threads work at once and search, the switch of the visuals, three forms, and the row that takes Cursio out of every agent: the Agents page's own item splits it"),
    // Mended to the new fact (b3783): the Browser's rows (how it stands, the panel, the search engine, the zoom, the browsers found, the profile) left `More` for a card of their own under a head, six rows, and `More` keeps four
    // (the pointer to the key for the screen, `Try it now`, Claude Code's limits and the switch of where the agent runs): both are within the rule, so the line that listed `fold tools` at ten is taken out.
    // New fact (b2780) and mended (b2837): the page had one switch of its own, `Show what's left` (key `limits_left`), alone under the cards of the plans that it turns, and so was a card of one row. The row
    // `Limits under tabs` (key `limits_in_list`) stands under it now: the card is two rows, which the rule allows, so the line that listed it is taken out.
    // The new fact (the Updates page): General opens with one line, `Updates`, that says in a word how Cursio stands and opens the page where everything that can be updated is; it is a pointer, so it counts as a row, and it
    // stands alone above the head `Startup`. The Software Update card of four rows that stood there is the page `Updates` now.
    ("General", "first", 1, "the one line that points to the Updates page stands alone above the head Startup: it is a way to a page and no setting, and a card of its own would hold nothing else"),
    // The new fact (the calm Permissions page): the group `Window capture` is its switch alone while the capture is off; its key and the switch of the words are drawn only while it is on, and a row that a switch
    // turns on is never dimmed (it is not drawn), so the card at the default settings is one row.
    ("Permissions", "Window capture", 1, "the switch of the capture of the window in front stands alone while it is off: the key and the words that belong to it are drawn only while it is on, and are two rows more"),
];

// ---- the cards of a page ------------------------------------------------------------------------------------------------------------

/// What a page is made of, as far as the rules care: the window test turns the `Item`s of a page into these, and a test of the rule itself
/// writes them by hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    /// A word over the card that follows.
    Head(String),
    /// A setting, a row of a card, by its title.
    Row(String),
    /// What says that the rows after it are a card of their own with no word over it.
    Break,
    /// Anything else that stands between cards (a block, a list, a form, a line about what is wrong).
    Other,
    /// A fold: a card of its own that a line opens, by its name, with this many rows in it.
    Fold(String, usize),
}

/// A card of rows, as the page lays it out: the word over it (none for the first of a page, and after a `Break`), the title of its first
/// row and how many rows it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CardOf {
    pub(crate) head: Option<String>,
    pub(crate) first: String,
    pub(crate) rows: usize,
}

/// The cards of a page, in order: the rows that follow one another are one card, closed by whatever is not a row, and a head is the word over
/// the card that comes next (not over one after something else). A fold is a card of its own.
pub(crate) fn cards_of(pieces: &[Piece]) -> Vec<CardOf> {
    let mut cards = Vec::new();
    let mut open: Option<CardOf> = None;
    let mut head: Option<String> = None;
    for piece in pieces {
        match piece {
            Piece::Row(title) => match open.as_mut() {
                Some(card) => card.rows += 1,
                None => open = Some(CardOf { head: head.take(), first: title.clone(), rows: 1 }),
            },
            Piece::Head(word) => {
                cards.extend(open.take());
                head = Some(word.clone());
            }
            Piece::Break | Piece::Other => {
                cards.extend(open.take());
                head = None;
            }
            Piece::Fold(name, inside) => {
                cards.extend(open.take());
                cards.push(CardOf { head: Some(format!("fold {name}")), first: String::new(), rows: *inside });
                head = None;
            }
        }
    }
    cards.extend(open.take());
    cards
}

/// The fewest rows a card may have, and the most.
pub(crate) const CARD_ROWS: (usize, usize) = (2, 8);

/// What is wrong with the cards of a page that is not in `later`: a card after the first with no head, a card of fewer rows than
/// `CARD_ROWS.0` or more than `CARD_ROWS.1`, a line of `later` for a card that is right, and a line of `later` for this page that names a
/// card that is not there (it is mended, or has another count).
pub(crate) fn card_faults(page: &str, pieces: &[Piece], later: &[(&str, &str, usize, &str)]) -> Vec<String> {
    let mut faults = Vec::new();
    let mut used = Vec::new();
    for (at, card) in cards_of(pieces).iter().enumerate() {
        let name = match (&card.head, at) {
            (Some(head), _) => head.clone(),
            (None, 0) => "first".to_string(),
            (None, _) => format!("no head, from {}", card.first),
        };
        let rows = format!("{} row{}", card.rows, if card.rows == 1 { "" } else { "s" });
        let headless = at > 0 && card.head.is_none();
        let wrong = headless || card.rows < CARD_ROWS.0 || card.rows > CARD_ROWS.1;
        let listed = later.iter().position(|(p, c, n, _)| *p == page && *c == name && *n == card.rows);
        used.extend(listed);
        match (wrong, listed) {
            (true, None) => faults.push(format!(
                "{page}: the card `{name}` has {rows}{} (a card is {} to {} rows under a head): mend the page, or say why in LATER_CARDS",
                if headless { " and no head" } else { "" },
                CARD_ROWS.0,
                CARD_ROWS.1
            )),
            (false, Some(line)) => faults.push(format!("{page}: the card `{name}` is right now ({rows}): take line {line} out of LATER_CARDS")),
            _ => {}
        }
    }
    for (line, (p, c, rows, why)) in later.iter().enumerate() {
        if *p == page && !used.contains(&line) {
            faults.push(format!("{page}: LATER_CARDS names the card `{c}` of {rows} rows, which the page does not have (take line {line} out; it was: {why})"));
        }
    }
    faults
}

// ---- the sources ---------------------------------------------------------------------------------------------------------------

/// How many times the program of this text draws a chip or a raw button: `Button::new(`, `widgets::chip(` and `controls::chip(`, on
/// lines that are not comments.
pub(crate) fn count_chips(text: &str) -> usize {
    program_lines(text)
        .into_iter()
        .filter(|line| !line.trim_start().starts_with("//"))
        .map(|line| ["Button::new(", "widgets::chip(", "controls::chip("].iter().map(|pattern| line.matches(pattern).count()).sum::<usize>())
        .sum()
}

/// How many Primary buttons the program of this text draws that do not wait for their form to be ready: a line that names `Kind::Primary` and
/// does not go on to an `else` is one.
pub(crate) fn count_primary(text: &str) -> usize {
    program_lines(text)
        .into_iter()
        .filter(|line| !line.trim_start().starts_with("//") && !line.contains("else"))
        .map(|line| line.matches("Kind::Primary").count())
        .sum()
}

/// What is wrong with a count against its table: a file that has more than its line says (or has no line), and a line that says more than
/// the file has. `what` is what is counted, `way` what to do instead.
pub(crate) fn budget_faults(what: &str, way: &str, found: &BTreeMap<String, usize>, table: &[(&str, usize, &str)]) -> Vec<String> {
    let mut faults = Vec::new();
    for (file, count) in found {
        let allowed = table.iter().find(|(path, ..)| path == file).map_or(0, |(_, count, _)| *count);
        if *count > allowed {
            faults.push(format!("{file}: {count} {what}, and the table says {allowed}: {way}"));
        }
    }
    for (file, allowed, why) in table {
        let count = found.get(*file).copied().unwrap_or(0);
        if count < *allowed {
            faults.push(format!("{file}: the table says {allowed} {what} and the file has {count}: lower the line (it was: {why})"));
        }
        if why.split_whitespace().count() < 4 {
            faults.push(format!("{file}: the reason of its line is not a reason: {why:?}"));
        }
    }
    faults
}

/// The `.rs` files of the settings window that are the program: `src/settings_ui.rs` and what is under `src/settings_ui/`, but not a file of tests.
fn settings_sources(root: &Path) -> Vec<PathBuf> {
    fn walk(dir: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        let mut entries: Vec<PathBuf> = entries.filter_map(|entry| entry.ok().map(|entry| entry.path())).collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, found);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                found.push(path);
            }
        }
    }
    let mut found = vec![root.join("src/settings_ui.rs")];
    walk(&root.join("src/settings_ui"), &mut found);
    found
        .into_iter()
        .filter(|path| {
            let shown = path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/");
            !crate::words_test::is_test_file(&shown)
        })
        .collect()
}

/// What `count` makes of each source of the settings window, by file, and only the files that have some.
fn counted_by_file(count: fn(&str) -> usize) -> BTreeMap<String, usize> {
    let root = crate::testkit::tree::root();
    let mut found = BTreeMap::new();
    for path in settings_sources(root) {
        let Ok(text) = fs::read_to_string(&path) else { continue };
        let n = count(&text);
        if n > 0 {
            found.insert(path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/"), n);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(n: usize) -> Vec<Piece> {
        (0..n).map(|at| Piece::Row(format!("row {at}"))).collect()
    }

    fn page(parts: &[(&str, usize)]) -> Vec<Piece> {
        parts.iter().flat_map(|(head, n)| std::iter::once(Piece::Head(head.to_string())).chain(rows(*n))).collect()
    }

    // ---- the fixtures: a page that breaks each rule is refused ----

    #[test]
    fn a_raw_chip_in_a_file_with_no_line_in_the_table_is_refused_and_said_how_to_mend() {
        let text = "fn pick() {\n    widgets::chip((\"x\", 1), \"A\", false, theme);\n}\n";
        assert_eq!(count_chips(text), 1);
        let found = BTreeMap::from([("src/settings_ui/fixture_page.rs".to_string(), count_chips(text))]);
        // A table with no line for the fixture's file (the real one has lines for other files, which a fixture does not have).
        let faults = budget_faults("chips", "make it a select, a track, a stepper, a picture tile or a key well", &found, &[]);
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(faults[0].contains("fixture_page.rs") && faults[0].contains("1 chips") && faults[0].contains("the table says 0"), "{faults:?}");
    }

    #[test]
    fn a_card_of_twelve_rows_is_refused_and_so_is_a_card_with_no_head_after_the_first_and_a_card_of_one() {
        let faults = card_faults("Fixture", &page(&[("Twelve", 12)]), &[]);
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(faults[0].contains("`Twelve` has 12 rows"), "{faults:?}");
        // The first card has no head and that is right; the second has none and is wrong; the third has one row.
        let mut pieces = rows(3);
        pieces.push(Piece::Break);
        pieces.extend(rows(3));
        pieces.extend(page(&[("Alone", 1)]));
        let faults = card_faults("Fixture", &pieces, &[]);
        assert_eq!(faults.len(), 2, "{faults:?}");
        assert!(faults[0].contains("`no head, from row 0` has 3 rows and no head"), "{faults:?}");
        assert!(faults[1].contains("`Alone` has 1 row ("), "{faults:?}");
    }

    #[test]
    fn a_page_of_cards_of_two_to_eight_rows_under_heads_is_clean_and_a_fold_is_a_card_of_its_own() {
        let mut pieces = rows(4);
        pieces.extend(page(&[("Size and text", 2), ("Tabs", 8)]));
        pieces.push(Piece::Fold("more".into(), 5));
        assert!(card_faults("Fixture", &pieces, &[]).is_empty());
        assert_eq!(cards_of(&pieces).len(), 4);
        // A card that is only a form or a list (`Other`) has no rows and is no card of rows; the rows after it open a card with no head.
        let mut pieces = vec![Piece::Head("Add".into()), Piece::Other];
        pieces.extend(rows(2));
        assert_eq!(cards_of(&pieces), vec![CardOf { head: None, first: "row 0".into(), rows: 2 }]);
    }

    #[test]
    fn a_card_that_is_in_the_table_is_let_through_and_a_line_that_is_not_true_any_more_is_refused() {
        let later: &[(&str, &str, usize, &str)] = &[("Fixture", "Twelve", 12, "to be split by the page's item")];
        assert!(card_faults("Fixture", &page(&[("Twelve", 12)]), later).is_empty());
        // Another count is a new fault, and the old line names a card that is gone.
        let faults = card_faults("Fixture", &page(&[("Twelve", 13)]), later);
        assert_eq!(faults.len(), 2, "{faults:?}");
        assert!(faults.iter().any(|fault| fault.contains("`Twelve` has 13 rows")), "{faults:?}");
        assert!(faults.iter().any(|fault| fault.contains("take line 0 out")), "{faults:?}");
        // The card is mended: the line has to go.
        let faults = card_faults("Fixture", &page(&[("Twelve", 6)]), later);
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(faults[0].contains("take line 0 out"), "{faults:?}");
        // A line of another page is not this page's business.
        assert!(card_faults("Other", &page(&[("Twelve", 6)]), later).is_empty());
    }

    #[test]
    fn chips_in_comments_and_in_the_unit_tests_of_a_file_are_not_counted_and_a_line_that_says_more_than_the_file_has_is_refused() {
        let text = "// widgets::chip( is what this does not use\nfn a() { Button::new(id); }\n#[cfg(test)]\nmod tests {\n    fn b() { widgets::chip(1); }\n}\n";
        assert_eq!(count_chips(text), 1);
        let found = BTreeMap::from([("a.rs".to_string(), 1)]);
        let faults = budget_faults("chips", "make it a select", &found, &[("a.rs", 2, "kept for a few more rows"), ("b.rs", 1, "a file that has none now")]);
        assert_eq!(faults.len(), 2, "{faults:?}");
        assert!(faults[0].contains("a.rs") && faults[0].contains("lower the line"), "{faults:?}");
        assert!(faults[1].contains("b.rs") && faults[1].contains("has 0"), "{faults:?}");
    }

    #[test]
    fn a_primary_button_that_waits_for_its_form_is_not_counted_and_one_that_does_not_is() {
        let text = "let a = widgets::button(\"x\", \"Add\", if ready { Kind::Primary } else { Kind::Secondary }, theme);\nlet b = widgets::button(\"y\", \"Go\", Kind::Primary, theme);\n";
        assert_eq!(count_primary(text), 1);
    }

    #[test]
    fn a_reason_in_a_table_is_a_sentence_and_not_a_word() {
        let found = BTreeMap::from([("a.rs".to_string(), 1)]);
        let faults = budget_faults("chips", "make it a select", &found, &[("a.rs", 1, "later")]);
        assert_eq!(faults.len(), 1, "{faults:?}");
        assert!(faults[0].contains("not a reason"), "{faults:?}");
        // The table of cards is read by the window test, which does not look at the reason, so it is looked at here.
        for (page, card, rows, why) in LATER_CARDS {
            assert!(why.split_whitespace().count() >= 4, "{page}, {card}: the reason is not a reason: {why:?}");
            assert!(*rows < CARD_ROWS.0 || *rows > CARD_ROWS.1 || card.starts_with("no head"), "{page}, {card}: {rows} rows is a card that is right");
        }
        // The same for the table of kinds, which has a line for each kind that the window test counts (a build with no window reads it here).
        for kind in [TRACK_OF_FOUR, CHIP_ROWS] {
            let line = KINDS_AT_REST.iter().find(|(name, ..)| *name == kind);
            assert!(line.is_some_and(|(_, _, why)| why.split_whitespace().count() >= 4), "{kind}: no line in KINDS_AT_REST, or its reason is not a reason");
        }
    }

    // ---- what stands today ----

    #[test]
    fn the_settings_draw_chips_and_raw_buttons_only_where_the_table_says() {
        let found = counted_by_file(count_chips);
        let faults = budget_faults("chips", "a choice is a select, a track, a stepper, a picture tile or a key well; an act is a button: or say why in CHOICE_LOOKS", &found, CHOICE_LOOKS);
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }

    #[test]
    fn only_one_primary_button_stands_at_rest_on_any_page_and_the_table_only_shrinks() {
        let at_rest: usize = PRIMARY_SITES.iter().filter(|(_, _, why)| why.starts_with("at rest:")).map(|(_, count, _)| *count).sum();
        assert_eq!(at_rest, 1, "the one Primary at rest is New automation: no other stands at rest, and when it goes the line goes");
    }

    #[test]
    fn the_settings_draw_a_primary_button_that_does_not_wait_for_its_form_only_where_the_table_says() {
        let found = counted_by_file(count_primary);
        let faults = budget_faults("Primary buttons", "one Primary at rest is the page's one act: say why in PRIMARY_SITES", &found, PRIMARY_SITES);
        assert!(faults.is_empty(), "{}", faults.join("\n"));
    }
}

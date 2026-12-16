//! The Diagnostics page of the settings (b2609): what `cursio doctor` and `cursio plugin doctor` say, in the window. It reads in the order a person needs it. `Needs attention` comes first and is there only
//! while something is not as it should be: each fault has its one line and one button (`diagnostics_attention.rs`). `Check again` stands at the head of the page, at the right of the name of its first
//! card. Then `Checks` (the session server, and `Agents and plugins` while nothing is wrong with them: what is wrong stands above and is not counted a second time),
//! `Logs & storage` (the logs with the buttons that open the log and show its folder, the config file the settings are kept in, what Cursio keeps on the disk) and `Report`, the card that shows the
//! report for an issue before it is copied (`diagnostics_report.rs`). Behind `More` stand the rest of what the doctor knows: the agents that are on this computer with their version and how their hooks stand,
//! the plugins as the plugin doctor tells them, the kinds of data that Cursio keeps, the level of the window's log and the live cards.
//!
//! The facts are the doctor's (`doctor::standing`, which reads what `cursio doctor --agents` reads, the doctor's own lines for the server and the log, and the diagnosis of
//! `cursio plugin doctor`): this file only puts sentences around them. A look at the computer asks the session server, which may take a few seconds, so it is made in the
//! background when the page is opened and when `Check again` is pressed, never while the page is drawn; until the first look is in, the page says it is looking. The rows are
//! planned first (`diagnostics_plan`) and built from the plan, and the search is given the same plan, so what is found is what is drawn. Every line under a name is ONE line (the calm shape of
//! `calm.rs`); what the doctor says in more is in the report that the button copies.

use super::*;
use super::diagnostics_attention::{self, Fault, Way};
use super::diagnostics_live::LiveView;
use super::diagnostics_report::{Preview, REPORT_TITLE, REPORT_WORDS};
use crate::doctor::standing::{Hooks, Look, PluginLine};
use crate::doctor::{self, Mark};

const LOOKING: &str = tr_const!("Looking at this computer\u{2026}");
const LEVEL_ABOUT: &str = tr_const!("The libraries under the window write to the log from this level on");

/// The four cards of the page, each under a small title of its own. `Needs attention` is there only while there is a fault.
const ATTENTION_GROUP: &str = tr_const!("Needs attention");
const CHECKS_GROUP: &str = tr_const!("Checks");
const STORED_GROUP: &str = tr_const!("Logs & storage");
const REPORT_GROUP: &str = tr_const!("Report");
/// What `Agents and plugins` says while nothing is wrong with them, and when the plugins could not be looked at (a session server that does not host them).
pub(super) const ALL_WELL: &str = tr_const!("No agent or plugin needs a look");
pub(super) const AGENTS_WELL: &str = tr_const!("No agent needs a look");

const ON_TITLE: &str = tr_const!("On this computer");
pub(super) const SERVER_TITLE: &str = tr_const!("Session server");
const LOGS_TITLE: &str = tr_const!("Logs");
const LEVEL_TITLE: &str = tr_const!("Log level");
const PLUGINS_TITLE: &str = tr_const!("Plugin check");
const AGAIN_TITLE: &str = tr_const!("Agents and plugins");
/// What the button at the head of the page is called to a search, and says.
const HEAD_TITLE: &str = tr_const!("Check again");
const FILE_TITLE: &str = tr_const!("Settings file");
const FILE_ABOUT: &str = tr_const!("Where these settings are kept; paste the path into an editor");
const FOLDER_TITLE: &str = tr_const!("Server folder");
/// The fold at the foot of the page.
pub(super) const MORE_ID: &str = "diagnostics-more";
const KEPT_TITLE: &str = tr_const!("Kept by Cursio");
const CHECKPOINTS_TITLE: &str = tr_const!("Checkpoints");
const PICTURES_TITLE: &str = tr_const!("Pictures");
const WEB_TITLE: &str = tr_const!("Web pages");
const ADAPTERS_TITLE: &str = tr_const!("Agent adapters");
const UPDATES_TITLE: &str = tr_const!("Downloaded updates");
const OTHER_TITLE: &str = tr_const!("Everything else");
const REMOVE_OLD: &str = tr_const!("Remove old versions");
const COUNTING: &str = tr_const!("Calculating total size\u{2026}");
const CHECKPOINTS_ABOUT: &str = tr_const!("The copies of folders that Undo all goes back to");
const PICTURES_ABOUT: &str = tr_const!("Pictures that were pasted into a Thread, that an agent gave, or that a capture took");
const WEB_ABOUT: &str = tr_const!("What the browser pane keeps: its cookies, its sites and its cache");
const ADAPTERS_ABOUT: &str = tr_const!("What Cursio runs to talk to your agents; only the newest version of each is needed");
const UPDATES_ABOUT: &str = tr_const!("What an update left on the disk after it was downloaded");
const OTHER_ABOUT: &str = tr_const!("The state of the window, the logs and the library");
const RESET_SIZES_TITLE: &str = tr_const!("Reset window sizes");
const RESET_SIZES_ABOUT: &str = tr_const!("Windows and side panels go back to their first sizes; tabs and settings stay");
const FORGET_TITLE: &str = tr_const!("Forget saved answers");
const FORGET_ABOUT: &str = tr_const!("Trusted links and keys that run a program ask again; settings stay");

/// The words of the rows about the agents. The NAMES of the agents are not here: a row of an agent is found by its own name (its title, and its key in `agent_words`), so that three
/// letters that are the name of one agent (`omp`) do not bring up the rows of every other (`search_ranking`).
const AGENT_WORDS: &str = "agents agent doctor diagnostics hooks installed silent stale trusted extension version newest newer update out adapter";
const SERVER_WORDS: &str = "session server running panes folder address connection doctor diagnostics kill end started stopped";
const LOGS_WORDS: &str =
    "logs log folder window server file show finder explorer size diagnostics doctor window log open output channel text editor started ended panic";
const LEVEL_WORDS: &str = "log logs level verbosity verbose debug warn warning warnings error errors info libraries diagnostics";
const PLUGIN_WORDS: &str = "plugins plugin doctor status running off needs approval build failed diagnosis diagnostics";
const AGAIN_WORDS: &str = "agents plugins diagnostics doctor";
/// What finds the button at the head of the page besides its name.
const HEAD_WORDS: &str = "look again check refresh reload rescan scan retry agents plugins diagnostics doctor";
// `is` stays in the words: a search wants every typed word somewhere, and `where is the config` has lost the one that the longer line under the row used to give.
const FILE_WORDS: &str = "settings file config file path copy config toml location where is folder cursio editor open find paste clipboard diagnostics";
const FOLDER_WORDS: &str = "session server folder address path connection where diagnostics";
const STORAGE_WORDS: &str = "storage disk space size how much big full data folder kept state clear cleanup free gigabytes megabytes finder show reveal diagnostics";
const CHECKPOINTS_WORDS: &str = "storage disk space checkpoints undo all shadow copies folders git size big diagnostics";
const PICTURES_WORDS: &str = "storage disk space pictures images pasted captures screenshots size big diagnostics";
const WEB_WORDS: &str = "storage disk space web pages browser cookies sites cache profile size big diagnostics";
const ADAPTERS_WORDS: &str = "storage disk space agent adapters adapter claude codex pi versions old remove clean cleanup free size big diagnostics";
const UPDATES_WORDS: &str = "storage disk space updates update downloaded download installer size big diagnostics";
const OTHER_WORDS: &str = "storage disk space everything else state logs library settings size diagnostics";
const RESET_SIZES_WORDS: &str = "reset window sizes size width panel panels sidebar list settings window default first original restore diagnostics";
const FORGET_WORDS: &str = "forget saved answers answer trusted links always open kind key keys run program ask again remembered allowed reset diagnostics";

/// What the page keeps: the last look, the plugins as the plugin doctor tells them, the report that was opened for a preview and whether it was copied.
#[derive(Default)]
pub(super) struct Diagnostics {
    /// What the last look at this computer found: none until the first one is in.
    pub(super) seen: Option<Look>,
    /// The look that is out now, which the page keeps so that a look that is not wanted any more (the page is opened again) is dropped.
    reading: Option<Task<()>>,
    /// The plugins of the window's list (`SettingsView::plugins`) as `cursio plugin doctor` tells them, said again when that list changes (a diagnosis may look for the log of a build).
    pub(super) plugins: Vec<PluginLine>,
    /// The report as it was when `Preview` was pressed, the one text that the card shows and `Copy diagnostics` copies (`diagnostics_report.rs`). None while the card is shut, and again as
    /// soon as a look is made again.
    pub(super) preview: Option<Preview>,
    /// Whether the button copied the report that the card shows: it says `Copied` then. It goes with the report that was copied.
    pub(super) copied: bool,
    /// The fault whose line was copied (`Copy command`): its button says `Copied` until the page is looked at again.
    pub(super) fix_copied: Option<String>,
    /// What the count of the folder that Cursio keeps says (`storage`): none until the page asked for it.
    pub(super) storage: Option<Kept>,
    /// The count that is out now, which the page keeps so that a count that is not wanted any more is dropped.
    counting: Option<Task<()>>,
    /// What the live cards keep (`diagnostics_live`): which are open, what the GPU said last, and the console.
    pub(super) live: super::diagnostics_live::Live,
    /// The reset whose button was pressed once and waits for the second press: a press on the other one moves the question to it, and a look at the computer (the page opened, `Check again`) drops it.
    pub(super) asked: Option<Reset>,
    /// The resets that were done since the page was last looked at: their buttons say `Done`.
    pub(super) done: Vec<Reset>,
    /// The resets of `done` that the window answered with nothing to take back (`sizes_were_reset`, `answers_were_forgotten`): their buttons say that, and not `Done`.
    pub(super) nothing: Vec<Reset>,
    /// Why the last `Remove old versions` left some of them where they were (the cause, in the words that go after a colon): the line of the adapters says so in place of its own until the button is pressed
    /// again or the page is looked at again.
    pub(super) removal_failed: Option<String>,
    /// How many times the page was told to look at the computer again: a test is given no look of its own (`diagnostics_look`), so it counts the asking.
    #[cfg(test)]
    pub(super) looks: usize,
}

/// How the count of the folder that Cursio keeps stands: out (it is made in the background), or in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    Counting,
    Counted(crate::storage::Usage),
    /// The old versions are being taken away (`Remove old versions` was pressed): the count that stood is kept until the new one is in.
    Removing(crate::storage::Usage),
}

/// How a line is inked: quiet for what is as it is, good for what works, care for what the person may look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    Quiet,
    Good,
    Care,
}

/// The two resets behind `More` (his b6168): the one that a button asks the window for, once it was asked twice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reset {
    /// `Reset window sizes`: the windows and the panels go back to the sizes they begin with.
    Sizes,
    /// `Forget saved answers`: the yes that was kept for a kind of link and for a key that runs a program is asked for again.
    Answers,
}

/// What the button of a reset says once it was done: `Done` where the window took something back, and that there was nothing where it had none to take (`nothing`: what the window said).
pub(super) fn done_word(which: Reset, nothing: &[Reset]) -> &'static str {
    match (nothing.contains(&which), which) {
        (false, _) => tr!("Done"),
        (true, Reset::Sizes) => tr!("Nothing to reset"),
        (true, Reset::Answers) => tr!("Nothing to forget"),
    }
}

/// The control at the right of a row.
enum Control {
    Nothing,
    /// A few words in an ink, named for the tests and scripts.
    Word { text: String, ink: Ink, probe: String },
    /// `Open log` on the window's own log and, once the look is in, `Show folder` on the folder of the logs: one row (his A1163d: they stood as two rows, `Logs` and `Window log`).
    Logs { folder: bool },
    /// The choice of the level that the window's log keeps (`log_level`).
    Level,
    /// `Show folder` on the folder that Cursio keeps.
    ShowData,
    /// `Copy path` on the file that the settings are kept in.
    SettingsFile,
    /// The size of the adapters, and `Remove old versions` beside it where there are versions that nothing runs from and that are not the newest; the button says it is at work while they are taken away.
    Adapters { text: String, probe: String, remove: bool, removing: bool },
    /// `Check again`: the computer is looked at again.
    Again,
    /// The button of one of the two resets: it asks first and does what it says when it is pressed again (`diagnostics_reset`).
    Reset(Reset),
}

/// One row, before it is built: what the page says and what the search is given.
struct Planned {
    title: &'static str,
    detail: Option<(String, Ink)>,
    words: &'static str,
    control: Control,
}

/// One card of the page under its small title.
struct Section {
    title: &'static str,
    parts: Vec<Part>,
}

/// The page as planned: its cards in their order, and what stands behind `More`.
struct Plan {
    sections: Vec<Section>,
    more: Vec<Part>,
}

/// A part of the page, in its order.
enum Part {
    Heading(&'static str),
    About(&'static str),
    Trouble(String),
    Row(Planned),
    /// A thing that is not as it should be, with its one button (`diagnostics_attention.rs`).
    Fault(Fault),
    /// The card of the report for an issue, with its preview (`diagnostics_report.rs`).
    Report,
    /// One of the live cards (`diagnostics_live`).
    Live(LiveView),
    /// The card `Server log` (`about_server_log.rs`): the end of what the session server wrote.
    ServerLog,
}

/// What Cursio keeps on this computer: the row that says how much disk its own folder takes and where it is (it goes in the card, and so does the row of the adapters while some of their versions are
/// old), then the kinds in it (behind `More`). The only thing here that deletes is `Remove old versions` on the adapters; for the rest it tells, and `Show folder` is how a person goes to what they
/// want to clear.
fn storage_parts(kept: Kept, removal_failed: Option<&str>) -> (Vec<Part>, Vec<Part>) {
    let row = |title, detail: Option<(String, Ink)>, words, control| Part::Row(Planned { title, detail, words, control });
    match kept {
        Kept::Counting => (vec![row(tr!(KEPT_TITLE), Some((tr!(COUNTING).to_string(), Ink::Quiet)), STORAGE_WORDS, Control::ShowData)], Vec::new()),
        Kept::Counted(usage) | Kept::Removing(usage) => {
            let removing = matches!(kept, Kept::Removing(_));
            let folder = crate::os_paths::shown(&crate::config::data_dir());
            let whole = crate::figures::size_words(usage.total);
            let said = if usage.more_than { tr_f!("At least {size} in {folder}", size = whole, folder = folder) } else { tr_f!("{size} in {folder}", size = whole, folder = folder) };
            let total = row(tr!(KEPT_TITLE), Some((said, Ink::Quiet)), STORAGE_WORDS, Control::ShowData);
            let size = |bytes: u64| {
                let size = crate::figures::size_words(bytes);
                if usage.more_than { tr_f!("At least {size}", size = size) } else { size }
            };
            // Each kind that Cursio keeps has its name, so that `Everything else` is what is left and stays small (his A1374: 2.3 of the 2.4 GB of a trial home were adapters, and stood as the rest).
            let kind = |title: &'static str, about: &'static str, words: &'static str, bytes: u64, probe: &str| {
                row(tr!(title), Some((tr!(about).to_string(), Ink::Quiet)), words, Control::Word { text: size(bytes), ink: Ink::Quiet, probe: probe.to_string() })
            };
            // The adapters say how much of them is old versions, where some are, and then have the button that takes them away. Where the last press left some of them, the line says why in its place.
            let old = usage.old_adapters > 0;
            let about = match removal_failed {
                Some(why) if old => (tr_f!("Old versions were not removed: {why}", why = why), Ink::Care),
                _ if old => (tr_f!("{size} of old versions that nothing uses", size = crate::figures::size_words(usage.old_adapters)), Ink::Quiet),
                _ => (tr!(ADAPTERS_ABOUT).to_string(), Ink::Quiet),
            };
            let control = Control::Adapters { text: size(usage.adapters), probe: "diagnostics-storage-adapters".to_string(), remove: old, removing };
            let adapters = row(tr!(ADAPTERS_TITLE), Some(about), ADAPTERS_WORDS, control);
            let mut kinds = vec![
                kind(CHECKPOINTS_TITLE, CHECKPOINTS_ABOUT, CHECKPOINTS_WORDS, usage.checkpoints, "diagnostics-storage-checkpoints"),
                kind(PICTURES_TITLE, PICTURES_ABOUT, PICTURES_WORDS, usage.pictures, "diagnostics-storage-pictures"),
                kind(WEB_TITLE, WEB_ABOUT, WEB_WORDS, usage.web, "diagnostics-storage-web"),
            ];
            // Old versions are what the size of the folder is made of and what a person can clear, so the adapters stand in the card beside the whole while some are old, and with the other kinds otherwise.
            let mut card = vec![total];
            if old {
                card.push(adapters);
            } else {
                kinds.push(adapters);
            }
            kinds.push(kind(UPDATES_TITLE, UPDATES_ABOUT, UPDATES_WORDS, usage.updates, "diagnostics-storage-updates"));
            kinds.push(kind(OTHER_TITLE, OTHER_ABOUT, OTHER_WORDS, usage.other(), "diagnostics-storage-other"));
            (card, kinds)
        }
    }
}

/// A text that depends on what was found, as the `&'static str` that the title of a row is: kept once for each text that was asked for (the plugins of a person are few, and a name
/// comes back as often as the page is drawn), as `editor_row::kept` does.
pub(super) fn kept(text: &str) -> &'static str {
    static KEPT: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut kept) = KEPT.lock() else { return "" };
    if let Some(known) = kept.iter().find(|known| **known == text) {
        return known;
    }
    let leaked: &'static str = Box::leak(text.to_string().into_boxed_str());
    kept.push(leaked);
    leaked
}

/// A title made with a value in it (`Get Claude Code`, from the row `Get {name}`), as the `&'static str` that a title is, and told to `i18n::source` with the English that it is in an
/// English window: the names of the head and of its line are made of that English, and no row of the table can tell a sentence with a value in it back, so a Russian window has the
/// names that an English one has. `key` is the row of the table and `hole` the name of its one hole.
pub(super) fn kept_told(key: &'static str, hole: &str, value: &str) -> &'static str {
    let shown = kept(&crate::i18n::told(key, &[], &[(hole, &value)]));
    crate::i18n::spoken_as(shown, kept(&key.replace(&format!("{{{hole}}}"), value)));
    shown
}

/// What the one search is given for the row of one agent: the words about the agents and the agent's own key (`omp`), kept once for each key.
fn agent_words(key: &str) -> &'static str {
    kept(&format!("{AGENT_WORDS} {key}"))
}

/// The ink of the words that say how the hooks of an agent stand: in place is good, and what needs a look is care.
pub(super) fn hooks_ink(hooks: Hooks) -> Ink {
    if hooks.needs_a_look() {
        Ink::Care
    } else if hooks == Hooks::Installed {
        Ink::Good
    } else {
        Ink::Quiet
    }
}

/// The lines of a text as ONE line: what the doctor says in several is joined with a middle dot, and the row cuts what is still longer than a line (`calm::cut_hint`).
fn one_line(text: &str) -> String {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>().join(" \u{b7} ")
}

/// The ink of a line of the doctor: its mark says it.
fn mark_ink(mark: Mark) -> Ink {
    match mark {
        Mark::Ok => Ink::Good,
        Mark::Fix => Ink::Care,
        Mark::Off => Ink::Quiet,
    }
}

/// How many of the plugins need a look, said of the whole. English says `need` for every number; Russian has the verb in the form of the number (`1 из 3 требует`, `2 из 3 требуют`).
fn plugins_need_a_look(bad: usize, total: usize) -> String {
    tr_n!(bad, "{n} of {total} need a look", "{n} of {total} need a look", total = total)
}

impl SettingsView {
    /// The page was opened, or `Check again` was pressed: the plugins are told again from the window's list, and the computer is looked at in the background. What the
    /// page knew stays until the new look is in. A test is not given a look (it would ask the real session server): it says what the look found (`diagnostics_found`).
    pub(super) fn diagnostics_look(&mut self, cx: &mut Context<Self>) {
        // The report that was opened, and what was copied, were of the page as it was: a new look has to be asked to be read again before it can be copied.
        self.report_let_go();
        self.diagnostics.fix_copied = None;
        // A question that was left open, and what was done, belong to the page as it was: the page begins again.
        self.diagnostics.asked = None;
        self.diagnostics.done.clear();
        self.diagnostics.nothing.clear();
        self.diagnostics.removal_failed = None;
        self.diagnostics_plugins_changed();
        #[cfg(test)]
        {
            self.diagnostics.looks += 1;
        }
        if cfg!(test) {
            return;
        }
        self.diagnostics.reading = Some(cx.spawn(async move |this, cx| {
            let look = cx.background_executor().spawn(async move { Look::read() }).await;
            let _ = this.update(cx, |this, cx| {
                this.diagnostics.reading = None;
                // A report that was opened while the look was out stands for the look before it.
                this.report_let_go();
                this.diagnostics.seen = Some(look);
                cx.notify();
            });
        }));
        // The folder that Cursio keeps is counted on a thread of its own too; a count that stood stays on the page until the new one is in.
        if self.diagnostics.storage.is_none() {
            self.diagnostics.storage = Some(Kept::Counting);
        }
        self.diagnostics.counting = Some(cx.spawn(async move |this, cx| {
            let usage = cx.background_executor().spawn(async move { crate::storage::measure(&crate::config::data_dir()) }).await;
            let _ = this.update(cx, |this, cx| {
                this.diagnostics.counting = None;
                this.diagnostics.storage = Some(Kept::Counted(usage));
                cx.notify();
            });
        }));
        cx.notify();
    }

    /// What is not as it should be, as THIS window can act on it: a window that keeps its data apart writes nothing in the folders of an agent, so what the sheet that writes would mend is told in words
    /// with where to do it, and has no button (`Fault::keep_apart`). Where no fault would open that sheet, the window is not asked what it keeps apart.
    fn diagnostics_faults(&self, look: &Look) -> Vec<Fault> {
        let mut found = diagnostics_attention::faults(look, &self.diagnostics.plugins, self.plugins.known);
        if found.iter().any(|fault| matches!(fault.way, Way::SetUp(_))) && self.setup_places().keeps_apart() {
            found.iter_mut().for_each(Fault::keep_apart);
        }
        found
    }

    /// The window's list of plugins is another (`set_plugins`): what the plugin doctor says of each is said again. A report that was opened for a preview stands for the plugins as they were; it is
    /// let go of by itself where they are told another way (`report_shown`).
    pub(super) fn diagnostics_plugins_changed(&mut self) {
        self.diagnostics.plugins = self.plugins.list.iter().map(PluginLine::of).collect();
    }

    /// Whether a look at this computer is out: `Check again` says so on its button, and the report waits for it.
    pub(super) fn diagnostics_is_reading(&self) -> bool {
        self.diagnostics.reading.is_some()
    }

    /// The test says what the look found.
    #[cfg(test)]
    pub(super) fn diagnostics_found(&mut self, look: Look, cx: &mut Context<Self>) {
        self.report_let_go();
        self.diagnostics.seen = Some(look);
        cx.notify();
    }

    /// The test says what the count of the folder that Cursio keeps found.
    #[cfg(test)]
    pub(super) fn diagnostics_counted(&mut self, kept: Kept, cx: &mut Context<Self>) {
        self.diagnostics.storage = Some(kept);
        cx.notify();
    }

    /// `Show folder` on the logs: the folder is shown where the system shows folders.
    fn diagnostics_show_logs(&mut self) {
        if let Some(look) = &self.diagnostics.seen {
            crate::files::open(&look.logs_dir, crate::files::Open::Show);
        }
    }

    /// `Open log`: the window's own log is opened where the system opens a file as text, as `Open settings file` opens the settings file.
    fn diagnostics_open_log(&mut self) {
        crate::files::open(&crate::window_log::path(), crate::files::Open::Text);
    }

    /// `Show folder` on the folder that Cursio keeps: the folder is shown where the system shows folders.
    fn diagnostics_show_data(&mut self) {
        crate::files::open(&crate::config::data_dir(), crate::files::Open::Show);
    }

    /// A press on `Reset window sizes` or on `Forget saved answers`: the first asks (and a press on the other one moves the question to it), the second tells the window to do it. What was done says `Done` on its
    /// button until the page is looked at again.
    fn diagnostics_reset(&mut self, which: Reset, cx: &mut Context<Self>) {
        if self.diagnostics.asked != Some(which) {
            self.diagnostics.asked = Some(which);
            cx.notify();
            return;
        }
        self.diagnostics.asked = None;
        if !self.diagnostics.done.contains(&which) {
            self.diagnostics.done.push(which);
        }
        // What the window said of the last time is of the last time: the button says `Done` until it says it again.
        self.diagnostics.nothing.retain(|one| *one != which);
        cx.emit(match which {
            Reset::Sizes => SettingsEvent::ResetWindowSizes,
            Reset::Answers => SettingsEvent::ForgetSavedAnswers,
        });
        cx.notify();
    }

    /// The window did what `Reset window sizes` asks and says whether a hand had kept any size (a width of a panel, a window that was not at the size it opens at): where none was, the button says that there was
    /// nothing to reset, and not `Done`.
    pub(crate) fn sizes_were_reset(&mut self, found: bool, cx: &mut Context<Self>) {
        self.diagnostics_reset_told(Reset::Sizes, found, cx);
    }

    /// The window did what `Forget saved answers` asks and says whether it had one to forget (a kind of link or a key that runs a program that was said yes to): where it had none, the button says that, and not `Done`.
    pub(crate) fn answers_were_forgotten(&mut self, found: bool, cx: &mut Context<Self>) {
        self.diagnostics_reset_told(Reset::Answers, found, cx);
    }

    fn diagnostics_reset_told(&mut self, which: Reset, found: bool, cx: &mut Context<Self>) {
        self.diagnostics.nothing.retain(|one| *one != which);
        if !found {
            self.diagnostics.nothing.push(which);
        }
        cx.notify();
    }

    /// Whether the button of `Reset window sizes` (`sizes`) or of `Forget saved answers` says that the window had nothing to take back.
    #[cfg(test)]
    pub(crate) fn reset_found_nothing(&self, sizes: bool) -> bool {
        self.diagnostics.nothing.contains(&if sizes { Reset::Sizes } else { Reset::Answers })
    }

    /// `Remove old versions` on the adapters: the versions that no program runs from and that are not the newest of their agent are taken away on a thread of their own (a few hundred
    /// megabytes of small files), and the folder is counted again when that is done. The page keeps what it said until the new count is in, and the button says that it is at work and waits.
    fn diagnostics_remove_old(&mut self, cx: &mut Context<Self>) {
        if !self.diagnostics_removal_begins(cx) {
            return;
        }
        // A test never touches the folder that Cursio keeps (as the count above is not made in a test): what goes is tested on a folder of its own (`adapters_prune_tests.rs`).
        if cfg!(test) {
            return;
        }
        self.diagnostics.counting = Some(cx.spawn(async move |this, cx| {
            let (removed, usage) = cx
                .background_executor()
                .spawn(async move {
                    let removed = crate::adapters::prune::remove_old_told(&crate::adapters::home());
                    (removed, crate::storage::measure(&crate::config::data_dir()))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.diagnostics.counting = None;
                this.diagnostics_removal_ends(removed.why, usage, cx);
            });
        }));
    }

    /// The press on `Remove old versions` is taken: the count that stands is kept and says that it is being worked on, so that the button waits and a second press starts nothing. False where there is no
    /// count to work from, or the old versions are being taken away already.
    pub(super) fn diagnostics_removal_begins(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(Kept::Counted(usage)) = self.diagnostics.storage else { return false };
        self.diagnostics.removal_failed = None;
        self.diagnostics.storage = Some(Kept::Removing(usage));
        cx.notify();
        true
    }

    /// The old versions are taken away and the folder is counted again: the new count stands, and where some of them stayed the line of the adapters says why.
    pub(super) fn diagnostics_removal_ends(&mut self, why: Option<String>, usage: crate::storage::Usage, cx: &mut Context<Self>) {
        self.diagnostics.removal_failed = why;
        self.diagnostics.storage = Some(Kept::Counted(usage));
        cx.notify();
    }

    /// The page as planned from what the last look found (or the line that says it is looking): its cards in their order, and what stands behind `More`.
    fn diagnostics_plan(&self) -> Plan {
        let seen = self.diagnostics.seen.as_ref();
        let row = |title, detail: Option<(String, Ink)>, words, control| Part::Row(Planned { title, detail, words, control });
        let looking = || Some((tr!(LOOKING).to_string(), Ink::Quiet));
        let (mut sections, mut more) = (Vec::new(), Vec::new());
        // What is not as it should be, first and only while there is something: each with its one line and its one button. The line that mends the session server stands under its row, where the button copies it.
        let faults = seen.map(|look| self.diagnostics_faults(look)).unwrap_or_default();
        if !faults.is_empty() {
            let mut parts = Vec::new();
            for fault in &faults {
                parts.push(Part::Fault(fault.clone()));
                if let Way::Copy(command) = &fault.way {
                    parts.push(Part::Trouble(tr_f!("To put it right, run `{fix}` in a terminal", fix = command)));
                }
            }
            sections.push(Section { title: ATTENTION_GROUP, parts });
        }
        // The checks. The session server: how it stands in a word, and under the name what the doctor says of it in one line (a server that answers wrongly is a fault and stands above, not here). While panes
        // run in a server that outlives the window, a server that is as it should be says what the two Quits do with them instead (b2275).
        let mut checks = Vec::new();
        if !faults.iter().any(|fault| fault.key == "server") {
            let server = match seen {
                None => (looking(), Control::Nothing),
                Some(look) => {
                    let line = doctor::server_line(&look.server);
                    let quits = match self.about.server {
                        Some(crate::session::Holder::Server(_)) => about_page::quit_line(self.about.panes, crate::keymap::live::shown("quit"), crate::keymap::live::shown("quit-and-end-sessions")),
                        _ => None,
                    };
                    let said = match quits {
                        Some(quits) if matches!(line.mark, Mark::Ok) => quits,
                        _ => line.says.clone(),
                    };
                    let word = match line.mark {
                        Mark::Ok => tr!("Running"),
                        Mark::Off => tr!("Not running"),
                        Mark::Fix => tr!("Needs a look"),
                    };
                    // The word at the right carries the colour of how the server stands; the line under the name is quiet while it is as it should be.
                    let under = if matches!(line.mark, Mark::Ok) { Ink::Quiet } else { mark_ink(line.mark) };
                    (Some((said, under)), Control::Word { text: word.to_string(), ink: mark_ink(line.mark), probe: "diagnostics-server".to_string() })
                }
            };
            checks.push(row(tr!(SERVER_TITLE), server.0, SERVER_WORDS, server.1));
        }
        // The agents and the plugins, as one verdict while nothing is wrong with them. What is wrong stands above, each with its button, and is not counted a second time here. A session server that does not
        // host the plugins leaves them unsaid: they were not looked at. The button that looks again stands at the head of the page (`diagnostics_head`).
        let wrong = faults.iter().filter(|fault| fault.key != "server").count();
        let verdict = match seen {
            None => looking(),
            Some(_) if wrong > 0 => None,
            Some(_) if self.plugins.known => Some((tr!(ALL_WELL).to_string(), Ink::Good)),
            Some(_) => Some((tr!(AGENTS_WELL).to_string(), Ink::Quiet)),
        };
        if verdict.is_some() {
            checks.push(row(tr!(AGAIN_TITLE), verdict, AGAIN_WORDS, Control::Nothing));
        }
        if !checks.is_empty() {
            sections.push(Section { title: CHECKS_GROUP, parts: checks });
        }
        // The logs, the file of the settings, and what Cursio keeps on the disk once the count was asked for (the page asks when it is opened): the whole is in the card and each kind that a person may
        // want to clear is behind `More`.
        let logs = match seen {
            None => (looking(), Control::Logs { folder: false }),
            Some(look) => (Some((doctor::window_log_line(&look.log).says, Ink::Quiet)), Control::Logs { folder: true }),
        };
        let mut stored = vec![
            row(tr!(LOGS_TITLE), logs.0, LOGS_WORDS, logs.1),
            row(tr!(FILE_TITLE), Some((tr!(FILE_ABOUT).to_string(), Ink::Quiet)), FILE_WORDS, Control::SettingsFile),
        ];
        let mut kinds = Vec::new();
        if let Some(kept) = self.diagnostics.storage {
            let (rows, parts) = storage_parts(kept, self.diagnostics.removal_failed.as_deref());
            stored.extend(rows);
            kinds = parts;
        }
        sections.push(Section { title: STORED_GROUP, parts: stored });
        // The report for an issue: read before it is copied.
        sections.push(Section { title: REPORT_GROUP, parts: vec![Part::Report] });
        // Behind `More`: how many of the agents are here, the folder of the server, the plugins, each agent that is here, the level of the log, the kinds of stored data and the live cards.
        let on = match seen {
            None => looking(),
            Some(look) => {
                let here = look.agents.iter().filter(|agent| agent.here()).count();
                let said = tr_n!(
                    here,
                    "{n} of the {total} agents Cursio knows is on this computer",
                    "{n} of the {total} agents Cursio knows are on this computer",
                    total = look.agents.len()
                );
                Some((said, Ink::Quiet))
            }
        };
        more.push(row(tr!(ON_TITLE), on, AGENT_WORDS, Control::Nothing));
        if let Some(look) = seen {
            more.push(row(tr!(FOLDER_TITLE), Some((look.server_folder.to_string(), Ink::Quiet)), FOLDER_WORDS, Control::Nothing));
        }
        // The plugins, as the window's list has them: the check says how they stand, and each one has a row under it.
        let lines = &self.diagnostics.plugins;
        let bad = lines.iter().filter(|line| !line.ok).count();
        let (said, ink) = if !self.plugins.known {
            (tr!("Not hosted by this session server").to_string(), Ink::Care)
        } else if lines.is_empty() {
            (tr!("No plugins are installed").to_string(), Ink::Quiet)
        } else if bad == 0 {
            (tr_n!(lines.len(), "{n} plugin, as it should be", "All {n} plugins are as they should be"), Ink::Good)
        } else {
            (plugins_need_a_look(bad, lines.len()), Ink::Care)
        };
        more.push(row(tr!(PLUGINS_TITLE), Some((said, ink)), PLUGIN_WORDS, Control::Nothing));
        if !self.plugins.known {
            more.push(Part::Trouble(tr!(crate::workspace::plugins::OLDER_SERVER).to_string()));
        } else {
            for line in lines {
                let ink = if !line.ok {
                    Ink::Care
                } else if line.status == "running" {
                    Ink::Good
                } else {
                    Ink::Quiet
                };
                let probe = format!("diagnostics-plugin-{}", probe::slug(&line.id, || "plugin".to_string()));
                // The word at the right is the state; the line under the name says what to do, and is left out where it would only say the state again.
                let (state, advice) = diagnostics_attention::plugin_words(line);
                let said = advice.map(|advice| (advice, if line.ok { Ink::Quiet } else { Ink::Care }));
                more.push(row(kept(line.title()), said, PLUGIN_WORDS, Control::Word { text: state, ink, probe }));
            }
        }
        // The agents that are here, once the look is in: the version and the hooks of each.
        if let Some(look) = seen {
            let here: Vec<_> = look.agents.iter().filter(|agent| agent.here()).collect();
            if !here.is_empty() {
                more.push(Part::Heading(tr!("Agents")));
            }
            for agent in here {
                let ink = if agent.needs_a_look() { Ink::Care } else { Ink::Quiet };
                let control = match (agent.hooks, agent.hooks_phrase()) {
                    (Some(hooks), Some(text)) => Control::Word { text, ink: hooks_ink(hooks), probe: format!("diagnostics-hooks-{}", agent.spec().key) },
                    _ => Control::Nothing,
                };
                more.push(row(agent.name(), Some((agent.lines_under_word().join(" \u{b7} "), ink)), agent_words(agent.spec().key), control));
            }
        }
        more.push(row(tr!(LEVEL_TITLE), Some((tr!(LEVEL_ABOUT).to_string(), Ink::Quiet)), LEVEL_WORDS, Control::Level));
        more.extend(kinds);
        // The two resets: each says in its one line what comes back and what stays, and its button asks once.
        more.push(row(tr!(RESET_SIZES_TITLE), Some((tr!(RESET_SIZES_ABOUT).to_string(), Ink::Quiet)), RESET_SIZES_WORDS, Control::Reset(Reset::Sizes)));
        more.push(row(tr!(FORGET_TITLE), Some((tr!(FORGET_ABOUT).to_string(), Ink::Quiet)), FORGET_WORDS, Control::Reset(Reset::Answers)));
        more.push(Part::ServerLog);
        // What is happening to the window now: four cards, each closed until a person opens it.
        let (live_heading, live_about) = Self::live_heading();
        more.push(Part::Heading(live_heading));
        more.push(Part::About(live_about));
        more.extend(LiveView::ALL.map(Part::Live));
        Plan { sections, more }
    }

    /// The control of a row, from its plan.
    fn diagnostics_control(&self, control: Control, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        match control {
            Control::Nothing => div().into_any_element(),
            Control::Word { text, ink, probe } => {
                let color = self.diagnostics_ink(ink);
                named(div().text_size(px(13.0)).text_color(color).child(SharedString::from(text)), move || probe).into_any_element()
            }
            Control::Logs { folder } => {
                let open = named(
                    widgets::button("diagnostics-open-log", tr!("Open log"), Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, _| this.diagnostics_open_log())),
                    || "diagnostics-open-log".to_string(),
                );
                let show = folder.then(|| {
                    named(
                        widgets::button("diagnostics-show-logs", tr!("Show folder"), Kind::Secondary, theme)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, _| this.diagnostics_show_logs())),
                        || "diagnostics-show-logs".to_string(),
                    )
                });
                div().flex().items_center().gap(px(controls::SM)).child(open).children(show).into_any_element()
            }
            Control::Level => named(
                self.segments(
                    "log-level",
                    &[
                        (tr!("Off"), crate::config::LogLevel::Off),
                        (tr!("Errors"), crate::config::LogLevel::Error),
                        (tr!("Warnings"), crate::config::LogLevel::Warn),
                        (tr!("Info"), crate::config::LogLevel::Info),
                    ],
                    self.config.log_level,
                    Pick::LogLevel,
                    cx,
                ),
                || "log-level".to_string(),
            )
            .into_any_element(),
            Control::ShowData => named(
                widgets::button("diagnostics-storage-show", tr!("Show folder"), Kind::Secondary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, _| this.diagnostics_show_data())),
                || "diagnostics-storage-show".to_string(),
            )
            .into_any_element(),
            Control::SettingsFile => named(
                widgets::button_of("about-copy-settings-path", &[tr!("Copy path"), tr!("Copied")], usize::from(self.about.path_copied), Kind::Secondary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.copy_settings_path(cx))),
                || "about-copy-settings-path".to_string(),
            )
            .into_any_element(),
            Control::Adapters { text, probe, remove, removing } => {
                let size = named(div().text_size(px(13.0)).text_color(self.diagnostics_ink(Ink::Quiet)).child(SharedString::from(text)), move || probe).into_any_element();
                let button = remove.then(|| {
                    named(
                        widgets::button("diagnostics-storage-remove-old", if removing { tr!("Removing\u{2026}") } else { tr!(REMOVE_OLD) }, Kind::Secondary, theme)
                            .disabled(removing)
                            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.diagnostics_remove_old(cx))),
                        || "diagnostics-storage-remove-old".to_string(),
                    )
                });
                div().flex().items_center().gap(px(controls::SM)).child(size).children(button).into_any_element()
            }
            Control::Again => named(
                widgets::button_of("diagnostics-check-again", &[tr!("Check again"), tr!("Looking\u{2026}")], usize::from(self.diagnostics.reading.is_some()), Kind::Secondary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.diagnostics_look(cx))),
                || "diagnostics-check-again".to_string(),
            )
            .into_any_element(),
            Control::Reset(which) => {
                let (id, first, second) = match which {
                    Reset::Sizes => ("diagnostics-reset-sizes", tr!("Reset"), tr!("Sure? Reset them")),
                    Reset::Answers => ("diagnostics-forget-answers", tr!("Forget"), tr!("Sure? Forget them")),
                };
                let asked = self.diagnostics.asked == Some(which);
                // The button that asks is the one that is red, and it is filled in its second press (as the reset of the browser's profile is); once it was done it says so in a plain one.
                let button = if !asked && self.diagnostics.done.contains(&which) {
                    widgets::button(id, done_word(which, &self.diagnostics.nothing), Kind::Secondary, theme)
                } else {
                    controls::destructive_button(id, if asked { second } else { first }, asked, theme)
                };
                named(button.on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.diagnostics_reset(which, cx))), move || id.to_string()).into_any_element()
            }
        }
    }

    pub(super) fn diagnostics_ink(&self, ink: Ink) -> Hsla {
        match ink {
            Ink::Quiet => self.theme.text_dim,
            Ink::Good => self.theme.ok,
            Ink::Care => self.theme.warn,
        }
    }

    /// One part of the plan, built: a row is a calm row whose line under the name is ONE line (the lines the doctor gives are joined, and what is longer than a line is cut).
    fn diagnostics_item(&self, part: Part, window: &Window, cx: &mut Context<Self>) -> Item {
        match part {
            Part::Heading(title) => Item::Heading(title),
            Part::About(about) => Item::About(about),
            Part::Trouble(words) => Item::Trouble(SharedString::from(words)),
            Part::Row(planned) => {
                // The rows whose line IS the value (how many agents are here, where the server keeps its files, that nothing needs a look) are drawn under the name; a quiet line that only says what a row does is a tip on it.
                let drawn = planned.words == AGENT_WORDS || planned.words == FOLDER_WORDS || planned.words == AGAIN_WORDS;
                let detail = planned.detail.map(|(words, ink)| (one_line(&words), self.diagnostics_ink(ink)));
                let control = self.diagnostics_control(planned.control, cx);
                calm::drawn_if(self.calm_told(planned.title, detail, planned.words, control), drawn)
            }
            // A fault is what the page found and not a setting: it is drawn with the page and the search does not list it (the rows that stand for what it is about are behind `More`). The session server is
            // the one row that is found where it stands, whether it is a fault or not.
            Part::Fault(fault) => {
                let detail = fault.says.as_ref().map(|words| (one_line(words), self.diagnostics_ink(Ink::Care)));
                let control = self.fault_control(&fault, cx);
                let server = fault.key == "server";
                let row = self.calm_told(fault.title, detail, if server { SERVER_WORDS } else { "" }, control);
                calm::drawn_if(if server { row } else { form::of_form(row) }, true)
            }
            Part::Report => self.report_item(cx),
            Part::Live(view) => Item::Card { label: view.title(), #[cfg(test)] words: view.words(), body: self.live_card(view, window, cx).into_any_element() },
            Part::ServerLog => self.server_log_item(cx),
        }
    }

    /// The name of the first card with `Check again` at its right, on one line: where the page begins is where its one button that asks is, with the name of the card as it is drawn over every card
    /// (`rhythm::group_label`, which keeps its name to the scripts). The line is as tall as the button, and takes back the room that a card after a block leaves (`room_over`) less the step of a name from its
    /// card, so that the card stands under it as it stands under a name.
    fn diagnostics_head(&self, title: &'static str, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let name = rhythm::group_label(tr!(title), "", &theme).into_any_element();
        let name = if self.stops.reading.get() { reader::heading(name, "settings-heading-diagnostics", tr!(title), reader::GROUP_LEVEL) } else { name };
        let again = self.diagnostics_control(Control::Again, cx);
        let head = div()
            .w_full()
            .flex_none()
            .min_h(px(controls::CONTROL))
            .mb(px(rhythm::LABEL_TO_CARD - controls::LG))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(controls::MD))
            .child(div().flex_1().min_w_0().child(name))
            .child(div().flex_none().pr(px(controls::MD)).child(again));
        Item::Block { label: tr!(HEAD_TITLE), #[cfg(test)] words: HEAD_WORDS, body: head.into_any_element() }
    }

    /// The items of the page: its cards under their titles, and `More` with the rest.
    pub(super) fn diagnostics_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        let Plan { sections, more } = self.diagnostics_plan();
        let mut items = Vec::new();
        for (at, Section { title, parts }) in sections.into_iter().enumerate() {
            let rows: Vec<Item> = parts.into_iter().map(|part| self.diagnostics_item(part, window, cx)).collect();
            if at == 0 {
                // The first card has its name and `Check again` on one line: the button stands where the page begins, and not in a row of a card below.
                items.push(self.diagnostics_head(title, cx));
                items.extend(rows);
                items.push(Item::Break);
            } else {
                items.extend(self.calm_group(calm::Group { title }, rows));
            }
        }
        let behind = more.into_iter().map(|part| self.diagnostics_item(part, window, cx)).collect();
        items.push(self.calm_more(calm::MoreFold { id: MORE_ID }, behind, cx));
        items
    }

    /// What a search looks through on the page: the rows of the plan, without building a control; what stands behind `More` names the fold, so that a search opens it.
    pub(super) fn diagnostics_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        let Plan { sections, more } = self.diagnostics_plan();
        let found = |parts: Vec<Part>, fold: Option<&'static str>| -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
            parts
                .into_iter()
                .filter_map(|part| match part {
                    Part::Row(planned) => Some((planned.title, planned.detail.map(|(words, _)| calm::cut_hint(&one_line(&words))).unwrap_or_default(), planned.words, fold)),
                    Part::Fault(fault) if fault.key == "server" => {
                        Some((fault.title, fault.says.as_deref().map(|says| calm::cut_hint(&one_line(says))).unwrap_or_default(), SERVER_WORDS, fold))
                    }
                    Part::Report => Some((tr!(REPORT_TITLE), String::new(), REPORT_WORDS, fold)),
                    Part::Live(view) => Some((view.title(), String::new(), view.words(), fold)),
                    Part::ServerLog => Some((tr!(about_server_log::SERVER_LOG_TITLE), String::new(), about_server_log::SERVER_LOG_WORDS, fold)),
                    _ => None,
                })
                .collect()
        };
        // The button at the head of the page is found by what it does.
        let mut entries = vec![(tr!(HEAD_TITLE), String::new(), HEAD_WORDS, None)];
        entries.extend(sections.into_iter().flat_map(|section| found(section.parts, None)));
        entries.extend(found(more, Some(MORE_ID)));
        entries
    }

    /// What the page says, for tests and scripts.
    pub(super) fn diagnostics_describe(&self) -> String {
        if self.page != Page::Diagnostics {
            return String::new();
        }
        let stored = match self.diagnostics.storage {
            None => String::new(),
            Some(Kept::Counting) => "  diagnostics storage: counting\n".to_string(),
            Some(Kept::Removing(usage)) => format!("  diagnostics storage: removing old versions ({} old)\n", crate::figures::size_words(usage.old_adapters)),
            Some(Kept::Counted(usage)) => format!(
                "  diagnostics storage: total {}; checkpoints {}; pictures {}; web {}; adapters {} (old {}); updates {}; everything else {}; at least: {}\n",
                crate::figures::size_words(usage.total),
                crate::figures::size_words(usage.checkpoints),
                crate::figures::size_words(usage.pictures),
                crate::figures::size_words(usage.web),
                crate::figures::size_words(usage.adapters),
                crate::figures::size_words(usage.old_adapters),
                crate::figures::size_words(usage.updates),
                crate::figures::size_words(usage.other()),
                usage.more_than
            ),
        };
        let Some(look) = &self.diagnostics.seen else {
            let mut out = "  diagnostics: looking\n".to_string();
            out.push_str(&stored);
            out.push_str(&self.live_describe());
            return out;
        };
        let here = look.agents.iter().filter(|agent| agent.here()).count();
        let mut out = format!(
            "  diagnostics: {here} agents here, {} away; server {}; plugins {}\n",
            look.agents.len() - here,
            doctor::server_line(&look.server).says,
            if self.plugins.known { "known" } else { "unknown" }
        );
        let faults = self.diagnostics_faults(look);
        if faults.is_empty() {
            out.push_str("  diagnostics attention: none\n");
        }
        for fault in &faults {
            out.push_str(&format!("  diagnostics attention {}: {}; {}; button {}\n", fault.key, fault.word, fault.says.as_deref().unwrap_or("-"), fault.way_word()));
        }
        for agent in look.agents.iter().filter(|agent| agent.here()) {
            let hooks = agent.hooks.map_or("unread", Hooks::word);
            out.push_str(&format!("  diagnostics agent {}: hooks {hooks}; {}\n", agent.spec().key, agent.lines_under_word().join(" | ")));
        }
        out.push_str(&format!("  diagnostics logs: {}\n", doctor::window_log_line(&look.log).says));
        for line in &self.diagnostics.plugins {
            out.push_str(&format!("  diagnostics plugin {}: {}; {}\n", line.id, line.status, line.diagnosis));
        }
        out.push_str(&stored);
        out.push_str(&self.live_describe());
        let report = match self.report_shown() {
            Some(_) if self.diagnostics.copied => "copied",
            Some(_) => "previewed",
            None => "ready",
        };
        out.push_str(&format!("  diagnostics report: {report}\n"));
        out
    }
}

#[cfg(test)]
mod plugins_need_a_look_tests {
    use super::*;

    #[test]
    fn the_line_of_the_plugins_that_need_a_look_has_its_russian_verb_in_the_form_of_their_number() {
        // In Russian the verb has the form of the number: 1 требует, 2 требуют, 5 требуют, 11 требуют, 21 требует, 22 требуют.
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        for (bad, verb) in [(1, "требует"), (2, "требуют"), (5, "требуют"), (11, "требуют"), (21, "требует"), (22, "требуют")] {
            let said = plugins_need_a_look(bad, 30);
            assert!(said.contains(&format!("{bad} из 30 {verb} ")), "{said}");
        }
    }
}

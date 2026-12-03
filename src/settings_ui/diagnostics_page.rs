//! The Diagnostics page of the settings (b2609): what `cursio doctor` and `cursio plugin doctor` say, in the window. Each agent that is on this computer with its version against the
//! newest one Cursio knows and how Cursio's hooks stand in it (installed, silent, stale), the session server and its folder, the log folder with a button that shows it, the plugins as
//! the plugin doctor tells them, and one button, `Copy report`, that puts all of it on the clipboard for an issue.
//!
//! The facts are the doctor's (`doctor::standing`, which reads what `cursio doctor --agents` reads, the doctor's own lines for the server and the log, and the diagnosis of
//! `cursio plugin doctor`): this file only puts sentences around them. A look at the computer asks the session server, which may take a few seconds, so it is made in the
//! background when the page is opened and when `Check again` is pressed, never while the page is drawn; until the first look is in, the page says it is looking. The rows are
//! planned first (`diagnostics_plan`) and built from the plan, and the search is given the same plan, so what is found is what is drawn.

use super::*;
use crate::doctor::standing::{self, Hooks, Look, PluginLine};
use crate::doctor::{self, Mark};
use super::diagnostics_live::LiveView;
use gpui_kit::ClipboardItem;

const LOOKING: &str = tr_const!("Looking at this computer\u{2026}");
const COMPUTER_ABOUT: &str = tr_const!(
    "What Cursio finds here: how many of the agents it knows are installed, the session server that keeps your panes running when the window is closed, the log files and the plugins."
);
const AGENTS_ABOUT: &str =
    tr_const!("Each agent on this computer: its version against the newest one known, and whether Cursio is told when it works or waits.");
const LEVEL_ABOUT: &str = tr_const!("What the libraries under the window say is kept in the window log from this level on. Off keeps nothing.");
const REPORT_ABOUT: &str = tr_const!("Everything on this page as one text for an issue. Your home folder is written as ~, and no key, token or environment is in it.");

const ON_TITLE: &str = tr_const!("On this computer");
const SERVER_TITLE: &str = tr_const!("Session server");
const LOGS_TITLE: &str = tr_const!("Logs");
const LEVEL_TITLE: &str = tr_const!("Log level");
const PLUGINS_TITLE: &str = tr_const!("Plugin check");
const AGAIN_TITLE: &str = tr_const!("Look again");
const REPORT_TITLE: &str = tr_const!("Report for an issue");
const KEPT_TITLE: &str = tr_const!("Kept by Cursio");
const CHECKPOINTS_TITLE: &str = tr_const!("Checkpoints");
const PICTURES_TITLE: &str = tr_const!("Pictures");
const WEB_TITLE: &str = tr_const!("Web pages");
const OTHER_TITLE: &str = tr_const!("Everything else");
const COUNTING: &str = tr_const!("Calculating total size\u{2026}");
const STORAGE_ABOUT: &str = tr_const!(
    "What Cursio keeps on this computer between runs, counted by the disk it takes. The worktrees of your tasks stand next to their projects and are not counted here."
);
const CHECKPOINTS_ABOUT: &str = tr_const!("The copies of folders that Undo All goes back to");
const PICTURES_ABOUT: &str = tr_const!("Pictures that were pasted into a Thread, that an agent gave, or that a capture took");
const WEB_ABOUT: &str = tr_const!("What the browser pane keeps: its cookies, its sites and its cache");
const OTHER_ABOUT: &str = tr_const!("The state of the window, the logs and the library");

/// The words of the rows about the agents. The NAMES of the agents are not here: a row of an agent is found by its own name (its title, and its key in `agent_words`), so that three
/// letters that are the name of one agent (`omp`) do not bring up the rows of every other (`search_ranking`).
const AGENT_WORDS: &str = "agents agent doctor diagnostics hooks installed silent stale trusted extension version newest newer update out adapter";
const SERVER_WORDS: &str = "session server running panes folder address connection doctor diagnostics kill end started stopped";
const LOGS_WORDS: &str =
    "logs log folder window server file show finder explorer size diagnostics doctor window log open output channel text editor started ended panic";
const LEVEL_WORDS: &str = "log logs level verbosity verbose debug warn warning warnings error errors info libraries diagnostics";
const PLUGIN_WORDS: &str = "plugins plugin doctor status running off needs approval build failed diagnosis diagnostics";
const AGAIN_WORDS: &str = "look again check refresh reload rescan scan diagnostics doctor";
const REPORT_WORDS: &str = "report issue bug problem copy clipboard paste support diagnostics doctor";
const STORAGE_WORDS: &str = "storage disk space size how much big full data folder kept state clear cleanup free gigabytes megabytes finder show reveal diagnostics";
const CHECKPOINTS_WORDS: &str = "storage disk space checkpoints undo all shadow copies folders git size big diagnostics";
const PICTURES_WORDS: &str = "storage disk space pictures images pasted captures screenshots size big diagnostics";
const WEB_WORDS: &str = "storage disk space web pages browser cookies sites cache profile size big diagnostics";
const OTHER_WORDS: &str = "storage disk space everything else state logs library settings size diagnostics";

/// What the page keeps: the last look, the plugins as the plugin doctor tells them, and whether the report was copied since the page was opened.
#[derive(Default)]
pub(super) struct Diagnostics {
    /// What the last look at this computer found: none until the first one is in.
    pub(super) seen: Option<Look>,
    /// The look that is out now, which the page keeps so that a look that is not wanted any more (the page is opened again) is dropped.
    reading: Option<Task<()>>,
    /// The plugins of the window's list (`SettingsView::plugins`) as `cursio plugin doctor` tells them, said again when that list changes (a diagnosis may look for the log of a build).
    pub(super) plugins: Vec<PluginLine>,
    /// Whether the button copied the report since the page was opened: it says `Copied` then.
    pub(super) copied: bool,
    /// What the count of the folder that Cursio keeps says (`storage`): none until the page asked for it.
    pub(super) storage: Option<Kept>,
    /// The count that is out now, which the page keeps so that a count that is not wanted any more is dropped.
    counting: Option<Task<()>>,
    /// What the live cards keep (`diagnostics_live`): which are open, what the GPU said last, and the console.
    pub(super) live: super::diagnostics_live::Live,
}

/// How the count of the folder that Cursio keeps stands: out (it is made in the background), or in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kept {
    Counting,
    Counted(crate::storage::Usage),
}

/// How a line is inked: quiet for what is as it is, good for what works, care for what the person may look at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    Quiet,
    Good,
    Care,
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
    /// `Check again`: the computer is looked at again.
    Again,
    /// `Copy report`, once there is a look to copy.
    Copy { ready: bool },
}

/// One row, before it is built: what the page says and what the search is given.
struct Planned {
    title: &'static str,
    detail: Option<(String, Ink)>,
    words: &'static str,
    control: Control,
}

/// A part of the page, in its order.
enum Part {
    Heading(&'static str),
    About(&'static str),
    Trouble(String),
    Row(Planned),
    /// One of the live cards (`diagnostics_live`).
    Live(LiveView),
}

/// The group `Storage`: how much disk Cursio's own folder takes and where it is, then the kinds in it. Nothing here deletes anything: it tells, and `Show folder` is how a person
/// goes to what they want to clear.
fn storage_parts(kept: Kept) -> Vec<Part> {
    let row = |title, detail: Option<(String, Ink)>, words, control| Part::Row(Planned { title, detail, words, control });
    let mut parts = vec![Part::Heading(tr!("Storage")), Part::About(tr!(STORAGE_ABOUT))];
    match kept {
        Kept::Counting => parts.push(row(tr!(KEPT_TITLE), Some((tr!(COUNTING).to_string(), Ink::Quiet)), STORAGE_WORDS, Control::ShowData)),
        Kept::Counted(usage) => {
            let folder = crate::os_paths::shown(&crate::config::data_dir());
            let whole = crate::storage::words(usage.total);
            let said = if usage.more_than { tr_f!("At least {size} in {folder}", size = whole, folder = folder) } else { tr_f!("{size} in {folder}", size = whole, folder = folder) };
            parts.push(row(tr!(KEPT_TITLE), Some((said, Ink::Quiet)), STORAGE_WORDS, Control::ShowData));
            let size = |bytes: u64| {
                let size = crate::storage::words(bytes);
                if usage.more_than { tr_f!("At least {size}", size = size) } else { size }
            };
            for (title, about, words, bytes, probe) in [
                (CHECKPOINTS_TITLE, CHECKPOINTS_ABOUT, CHECKPOINTS_WORDS, usage.checkpoints, "diagnostics-storage-checkpoints"),
                (PICTURES_TITLE, PICTURES_ABOUT, PICTURES_WORDS, usage.pictures, "diagnostics-storage-pictures"),
                (WEB_TITLE, WEB_ABOUT, WEB_WORDS, usage.web, "diagnostics-storage-web"),
                (OTHER_TITLE, OTHER_ABOUT, OTHER_WORDS, usage.other(), "diagnostics-storage-other"),
            ] {
                parts.push(row(tr!(title), Some((tr!(about).to_string(), Ink::Quiet)), words, Control::Word { text: size(bytes), ink: Ink::Quiet, probe: probe.to_string() }));
            }
        }
    }
    parts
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

/// The ink of a line of the doctor: its mark says it.
fn mark_ink(mark: Mark) -> Ink {
    match mark {
        Mark::Ok => Ink::Good,
        Mark::Fix => Ink::Care,
        Mark::Off => Ink::Quiet,
    }
}

impl SettingsView {
    /// The page was opened, or `Check again` was pressed: the plugins are told again from the window's list, and the computer is looked at in the background. What the
    /// page knew stays until the new look is in. A test is not given a look (it would ask the real session server): it says what the look found (`diagnostics_found`).
    pub(super) fn diagnostics_look(&mut self, cx: &mut Context<Self>) {
        self.diagnostics.copied = false;
        self.diagnostics_plugins_changed();
        if cfg!(test) {
            return;
        }
        self.diagnostics.reading = Some(cx.spawn(async move |this, cx| {
            let look = cx.background_executor().spawn(async move { Look::read() }).await;
            let _ = this.update(cx, |this, cx| {
                this.diagnostics.reading = None;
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

    /// The window's list of plugins is another (`set_plugins`): what the plugin doctor says of each is said again.
    pub(super) fn diagnostics_plugins_changed(&mut self) {
        self.diagnostics.plugins = self.plugins.list.iter().map(PluginLine::of).collect();
    }

    /// The test says what the look found.
    #[cfg(test)]
    pub(super) fn diagnostics_found(&mut self, look: Look, cx: &mut Context<Self>) {
        self.diagnostics.seen = Some(look);
        cx.notify();
    }

    /// The test says what the count of the folder that Cursio keeps found.
    #[cfg(test)]
    pub(super) fn diagnostics_counted(&mut self, kept: Kept, cx: &mut Context<Self>) {
        self.diagnostics.storage = Some(kept);
        cx.notify();
    }

    /// `Copy report`: the text of the page for an issue goes on the clipboard. The home folder is written `~` in it, and a key or a token that a program said is taken out.
    fn diagnostics_copy(&mut self, cx: &mut Context<Self>) {
        let Some(look) = &self.diagnostics.seen else { return };
        let home = crate::os_paths::home_dir().to_string_lossy().into_owned();
        let text = standing::report_text(look, &self.diagnostics.plugins, self.plugins.known, &home);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.diagnostics.copied = true;
        cx.notify();
    }

    /// `Show folder` on the logs: the folder is shown where the system shows folders.
    fn diagnostics_show_logs(&mut self) {
        if let Some(look) = &self.diagnostics.seen {
            crate::files::open(&look.logs_dir, crate::files::Open::Show);
        }
    }

    /// `Open log`: the window's own log is opened where the system opens a file as text, as `Open config file` opens the config.
    fn diagnostics_open_log(&mut self) {
        crate::files::open(&crate::window_log::path(), crate::files::Open::Text);
    }

    /// `Show folder` on the folder that Cursio keeps: the folder is shown where the system shows folders.
    fn diagnostics_show_data(&mut self) {
        crate::files::open(&crate::config::data_dir(), crate::files::Open::Show);
    }

    /// The parts of the page, in their order, from what the last look found (or the line that says it is looking).
    fn diagnostics_plan(&self) -> Vec<Part> {
        let seen = self.diagnostics.seen.as_ref();
        let row = |title, detail: Option<(String, Ink)>, words, control| Part::Row(Planned { title, detail, words, control });
        let looking = || Some((tr!(LOOKING).to_string(), Ink::Quiet));
        // The card of the computer is two rows or more whatever the look has found (a card is two to eight rows): how many of the agents are here and the names of the others,
        // the session server, the logs and the plugin check. The agents that ARE here have a card of their own under it, once the look is in.
        let mut plan = vec![Part::Heading(tr!("This computer")), Part::About(tr!(COMPUTER_ABOUT))];
        let on = match seen {
            None => looking(),
            Some(look) => {
                let here = look.agents.iter().filter(|agent| agent.here()).count();
                let mut said = tr_n!(
                    here,
                    "{n} of the {total} agents Cursio knows is on this computer",
                    "{n} of the {total} agents Cursio knows are on this computer",
                    total = look.agents.len()
                );
                let away = standing::away(look);
                if !away.is_empty() {
                    said.push('\n');
                    said.push_str(&tr_f!("Not here: {names}", names = away.join(", ")));
                }
                Some((said, Ink::Quiet))
            }
        };
        plan.push(row(tr!(ON_TITLE), on, AGENT_WORDS, Control::Nothing));
        let server = match seen {
            None => (looking(), Control::Nothing),
            Some(look) => {
                let line = doctor::server_line(&look.server);
                let mut said = line.says.clone();
                if let Some(fix) = &line.fix {
                    said.push('\n');
                    said.push_str(&tr_f!("To put it right, run `{fix}` in a terminal", fix = fix));
                }
                said.push('\n');
                said.push_str(&tr_f!("Folder: {folder}", folder = look.server_folder));
                let word = match line.mark {
                    Mark::Ok => tr!("Running"),
                    Mark::Off => tr!("Not running"),
                    Mark::Fix => tr!("Needs a look"),
                };
                // The word at the right carries the colour of how the server stands; the lines under it (how many panes, and a path) are quiet while it is as it should be, and take the colour only for a fault.
                let under = if matches!(line.mark, Mark::Ok) { Ink::Quiet } else { mark_ink(line.mark) };
                (Some((said, under)), Control::Word { text: word.to_string(), ink: mark_ink(line.mark), probe: "diagnostics-server".to_string() })
            }
        };
        plan.push(row(tr!(SERVER_TITLE), server.0, SERVER_WORDS, server.1));
        let logs = match seen {
            None => (looking(), Control::Logs { folder: false }),
            Some(look) => (Some((doctor::window_log_line(&look.log).says, Ink::Quiet)), Control::Logs { folder: true }),
        };
        plan.push(row(tr!(LOGS_TITLE), logs.0, LOGS_WORDS, logs.1));
        plan.push(row(tr!(LEVEL_TITLE), Some((tr!(LEVEL_ABOUT).to_string(), Ink::Quiet)), LEVEL_WORDS, Control::Level));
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
            (tr_f!("{bad} of {total} need a look", bad = bad, total = lines.len()), Ink::Care)
        };
        plan.push(row(tr!(PLUGINS_TITLE), Some((said, ink)), PLUGIN_WORDS, Control::Nothing));
        if !self.plugins.known {
            plan.push(Part::Trouble(tr!(crate::workspace::plugins::OLDER_SERVER).to_string()));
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
                plan.push(row(kept(line.title()), Some((line.diagnosis.clone(), if line.ok { Ink::Quiet } else { Ink::Care })), PLUGIN_WORDS, Control::Word { text: line.status.clone(), ink, probe }));
            }
        }
        // The agents that are here, once the look is in: the version and the hooks of each.
        if let Some(look) = seen {
            let here: Vec<_> = look.agents.iter().filter(|agent| agent.here()).collect();
            if !here.is_empty() {
                plan.push(Part::Heading(tr!("Agents")));
                plan.push(Part::About(tr!(AGENTS_ABOUT)));
            }
            for agent in here {
                let ink = if agent.needs_a_look() { Ink::Care } else { Ink::Quiet };
                let control = match (agent.hooks, agent.hooks_phrase()) {
                    (Some(hooks), Some(text)) => Control::Word { text, ink: hooks_ink(hooks), probe: format!("diagnostics-hooks-{}", agent.spec().key) },
                    _ => Control::Nothing,
                };
                plan.push(row(agent.name(), Some((agent.lines_under_word().join("\n"), ink)), agent_words(agent.spec().key), control));
            }
        }
        // What Cursio keeps on this computer, once the count was asked for (the page asks when it is opened): the whole and each kind that a person may want to clear.
        if let Some(kept) = self.diagnostics.storage {
            plan.extend(storage_parts(kept));
        }
        // What is happening to the window now: four cards, each closed until a person opens it.
        let (live_heading, live_about) = Self::live_heading();
        plan.push(Part::Heading(live_heading));
        plan.push(Part::About(live_about));
        plan.extend(LiveView::ALL.map(Part::Live));
        // The report: the look again, and the text for an issue (which waits for the first look: there is nothing to copy before it).
        plan.push(Part::Heading(tr!("Report")));
        plan.push(Part::About(tr!(REPORT_ABOUT)));
        plan.push(row(tr!(AGAIN_TITLE), None, AGAIN_WORDS, Control::Again));
        plan.push(row(tr!(REPORT_TITLE), None, REPORT_WORDS, Control::Copy { ready: seen.is_some() }));
        plan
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
            Control::Again => named(
                widgets::button("diagnostics-check-again", if self.diagnostics.reading.is_some() { tr!("Looking\u{2026}") } else { tr!("Check again") }, Kind::Secondary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.diagnostics_look(cx))),
                || "diagnostics-check-again".to_string(),
            )
            .into_any_element(),
            Control::Copy { ready: false } => div().into_any_element(),
            Control::Copy { ready: true } => named(
                widgets::button("diagnostics-copy-report", if self.diagnostics.copied { tr!("Copied") } else { tr!("Copy report") }, Kind::Secondary, theme)
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.diagnostics_copy(cx))),
                || "diagnostics-copy-report".to_string(),
            )
            .into_any_element(),
        }
    }

    pub(super) fn diagnostics_ink(&self, ink: Ink) -> Hsla {
        match ink {
            Ink::Quiet => self.theme.text_dim,
            Ink::Good => self.theme.ok,
            Ink::Care => self.theme.warn,
        }
    }

    /// The items of the page.
    pub(super) fn diagnostics_items(&self, window: &Window, cx: &mut Context<Self>) -> Vec<Item> {
        self.diagnostics_plan()
            .into_iter()
            .map(|part| match part {
                Part::Heading(title) => Item::Heading(title),
                Part::About(about) => Item::About(about),
                Part::Trouble(words) => Item::Trouble(SharedString::from(words)),
                Part::Row(planned) => {
                    let detail = planned.detail.map(|(words, ink)| (SharedString::from(words), self.diagnostics_ink(ink)));
                    let control = self.diagnostics_control(planned.control, cx);
                    self.row_told(planned.title, detail, planned.words, control)
                }
                Part::Live(view) => Item::Card { label: view.title(), words: view.words(), body: self.live_card(view, window, cx).into_any_element() },
            })
            .collect()
    }

    /// What a search looks through on the page: the rows of the plan, without building a control.
    pub(super) fn diagnostics_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        self.diagnostics_plan()
            .into_iter()
            .filter_map(|part| match part {
                Part::Row(planned) => Some((planned.title, planned.detail.map(|(words, _)| words).unwrap_or_default(), planned.words, None)),
                Part::Live(view) => Some((view.title(), String::new(), view.words(), None)),
                _ => None,
            })
            .collect()
    }

    /// What the page says, for tests and scripts.
    pub(super) fn diagnostics_describe(&self) -> String {
        if self.page != Page::Diagnostics {
            return String::new();
        }
        let stored = match self.diagnostics.storage {
            None => String::new(),
            Some(Kept::Counting) => "  diagnostics storage: counting\n".to_string(),
            Some(Kept::Counted(usage)) => format!(
                "  diagnostics storage: total {}; checkpoints {}; pictures {}; web {}; everything else {}; at least: {}\n",
                crate::storage::words(usage.total),
                crate::storage::words(usage.checkpoints),
                crate::storage::words(usage.pictures),
                crate::storage::words(usage.web),
                crate::storage::words(usage.other()),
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
        out.push_str(&format!("  diagnostics report: {}\n", if self.diagnostics.copied { "copied" } else { "ready" }));
        out
    }
}

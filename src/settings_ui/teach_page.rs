//! What the Agents page says about teaching the agents about Cursio, and the two caps on agents that start agents under it.
//!
//! Teaching an agent is what the Set up switch of its row does with the skill (`agents_page`): `teach_apply` links the built-in `cursio`
//! skill (`library::builtin_skills`) in the agent's skills folder, adds Cursio's start-of-session hook entry to that agent's own settings
//! (`install::change_in_folder`) so a session started inside Cursio is told where it is and what it can do, and takes away only what is
//! Cursio's (the skill link and the hook entry that runs Cursio's command), leaving everything else in the agent's settings untouched. The
//! welcome's one switch asks the same of every agent it finds, through `agents_page::change`, the code of the Set up switch. A switch of
//! the page turns just the start-of-session note (`tell_agents`) off and on without touching the skill.
//! The caps are `[orchestration]` of the config, which the server reads at each start, so a change is in force at once.

use super::*;
use crate::config::{HelpersClose, HelpersOpen};
use crate::hint::Line;
use crate::library::{Agent as Who, Folders, Library, State as Has};
use crate::library_cmd::{self, Said};
use crate::library_skills;

/// The skill that is given: the one that is built into Cursio.
pub(super) const SKILL: &str = "cursio";
/// Title of the switch that toggles `tell_agents` without touching the skill: the second half of what teaching does, named for what
/// it is and not a second name for the whole.
const TELL_AGENTS: &str = tr_const!("Note at the start of a session");
/// What the row of that switch says under its title, and what the page's search lists it with. The note is said by the hook of an agent
/// when a session STARTS (`hooks::session_start_note_reply`: a start, a resume or a cleared context), so a session that goes on is not
/// told again: the last sentence says which sessions a change reaches (Rex: "Changes apply to new agent sessions").
pub(super) const TELL_AGENTS_ABOUT: &str =
    tr_const!("Tells the agent where it is and what it can do. The skill stays when this is off. Changes apply to new sessions");
/// The line that the row of the note adds to its words while the note is off (`fix405`): the switches of its five lines are shut until the note is
/// on, and this is where a person reads what to do. It is said once, here, and not on each of the five.
const TURN_ON_FOR_LINES: &str = tr_const!("Turn this on to choose which lines the note says.");

/// What the row of the note says under its title: what the note is, and while it is off the one line above. The row and the search's table say it
/// with this one function, so that they are kept equal.
pub(super) fn tell_agents_words(note_on: bool) -> String {
    if note_on { tr!(TELL_AGENTS_ABOUT).to_string() } else { format!("{}. {}", tr!(TELL_AGENTS_ABOUT), tr!(TURN_ON_FOR_LINES)) }
}
/// Title of the switch that asks agents to name their own tab (`agents_name_tabs`, `build105`).
pub(super) const NAME_TABS: &str = tr_const!("Agents name their tabs");
/// What a search finds that switch by.
pub(super) const NAME_TABS_WORDS: &str = "name names naming tab tabs title label rename agents cursio name agents_name_tabs";
/// Title of the master switch of remote control (`remote_control`, `build105`, t6), and what a search finds it by.
pub(super) const REMOTE_CONTROL: &str = tr_const!("Let agents control Cursio");
// `Thread` has its capital on purpose (r138): the search lower-cases the keywords (`settings_search::lower`), so a person who types `thread` finds the
// switch that covers a Thread's tools, and the words test keeps a lower-case `thread` out of the window, so no `words-allow` marker is spent on it.
pub(super) const REMOTE_CONTROL_WORDS: &str =
    "remote control master switch agents programs allow shut off cap limit focus start tools Thread remote_control";
/// What the two switches that the master shuts say under their title while it is off; the control at the right of the row says `Off`.
pub(super) const SHUT_BY_MASTER: &str = tr_const!("Off while remote control is off");
/// What a search finds the two switches that the master shuts by.
const START_AGENTS_WORDS: &str = "teach orchestration subagents workers spawn start agents allow cap limit off on";
const BRING_FRONT_WORDS: &str = "teach tab tabs focus front go note move allow agents bring may_focus";
/// How far the steppers go: the levels down, and the agents each.
const LEVELS: (u32, u32) = (1, 3);
const EACH: (u32, u32) = (1, 12);
/// How far the stepper of the Threads that work at once goes: one to sixteen, and off below one (`max_working_threads`).
const WORKING: (u32, u32) = (1, 16);
/// What a search finds the row of the Threads that work at once by: a list of lower-case words with no mark, which the words tests take for what a person types and not for
/// what a person reads.
pub(super) const WORK_LIMIT_WORDS: &str = "teach threads working work at once limit most concurrent concurrency parallel queue wait max working";

/// The title of the row of the limit on how many Threads work at once, which is no part of the cap on what one agent starts (`Agents each`).
pub(super) fn work_limit_title() -> &'static str {
    tr!("Threads working at once")
}

/// What that row says under its title.
pub(super) fn work_limit_about() -> &'static str {
    tr!("On this computer; a message past it waits in its Queue until a Thread stops")
}

/// What the stepper of the limit shows: the number, or `Off` where nothing is limited.
fn work_limit_shown(working: Option<u32>) -> String {
    working.map_or_else(|| tr!("Off").to_string(), |most| most.to_string())
}

/// Title of the choice of where a helper opens (`helpers_open`), and what a search finds it by.
pub(super) const HELPERS_OPEN: &str = tr_const!("Workers open");
pub(super) const HELPERS_OPEN_WORDS: &str = "teach orchestration workers helpers open tab tabs beside manager panes split place where helpers_open";

/// What the row of `Helpers open` says under its title for each choice: the first sentence of the one that is chosen, in the words of the page.
pub(super) fn helpers_open_words(open: HelpersOpen) -> &'static str {
    match open {
        HelpersOpen::Tab => tr!("Each worker is a tab of its own, listed under its Manager's row"),
        HelpersOpen::Beside => tr!("The first worker opens beside its Manager, the second under it, and the rest in tabs"),
    }
}

/// Title of the choice of how long the tab of a finished helper stays (`helpers_close`), and what a search finds it by.
pub(super) const HELPERS_CLOSE: &str = tr_const!("Close finished workers");
pub(super) const HELPERS_CLOSE_WORDS: &str = "teach orchestration workers helpers close closes closed finished done tab tabs after minutes hour never pinned";

/// What the row of `Close finished workers` says under its title for each choice.
pub(super) fn helpers_close_words(close: HelpersClose) -> &'static str {
    match close {
        HelpersClose::Never => tr!("A finished worker's tab stays until you close it"),
        HelpersClose::After5 => tr!("A finished worker's tab closes 5 minutes after you read it; a pinned tab stays"),
        HelpersClose::After30 => tr!("A finished worker's tab closes 30 minutes after you read it; a pinned tab stays"),
        HelpersClose::After60 => tr!("A finished worker's tab closes an hour after you read it; a pinned tab stays"),
    }
}

/// What `cursio library` is given to teach these agents, or to take the skill from them.
fn args(remove: bool, agents: &[Who]) -> Vec<String> {
    let mut args = vec![if remove { "uninstall" } else { "install" }.to_string(), SKILL.to_string()];
    for agent in agents {
        args.push("--agent".to_string());
        args.push(agent.word().to_string());
    }
    args
}

/// Links (or removes) the `cursio` skill and installs (or removes) Cursio's session hooks in `folders` for `agents`.
pub(crate) fn teach_apply(
    library: &Library,
    folders: &Folders,
    remove: bool,
    agents: &[Who],
) -> Vec<(String, bool)> {
    if agents.is_empty() {
        return Vec::new();
    }
    let mut said = Said::default();
    library_cmd::run_with(library, folders, &args(remove, agents), &mut said);
    let mut lines = said_lines(&said);
    let verb = if remove { "uninstall" } else { "install" };
    let after_skills = library_skills::chips(library, folders, SKILL);
    for &agent in agents {
        if !agent.can_take_hint() {
            continue;
        }
        // A skill that is not there after an install could not be put in, and one that is in the way was left alone: the hooks are not put in
        // beside it, so that a Set up that fails has written none of them (the failure is in `lines`, for `agents_page::change` to take back what
        // the run did write).
        if !remove
            && matches!(
                after_skills.iter().find(|(who, _)| *who == agent),
                Some((_, Has::Different(_) | Has::Not))
            )
        {
            continue;
        }
        let (hook_lines, problem) = crate::install::change_in_folder(verb, agent.word(), folders.folder(agent));
        for line in hook_lines {
            lines.push((format!("{}: {line}", agent.title()), false));
        }
        if let Some(problem) = problem {
            lines.push((format!("{}: {problem}", agent.title()), true));
        }
    }
    lines
}

/// What a run said, a line each: what the command printed, and what it complained of (those are the failures).
fn said_lines(said: &Said) -> Vec<(String, bool)> {
    let mut lines: Vec<(String, bool)> = said
        .out
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| (line.trim_start_matches("! ").to_string(), line.starts_with("! ")))
        .collect();
    lines.extend(said.err.lines().map(|line| (line.trim_start_matches("cursio library: ").to_string(), true)));
    lines
}

/// A small number in words, as the caps are told: `six`; a large one as it is. In another language than English the number is a digit, which its counted noun
/// (`{words} agent`) agrees with.
fn number_word(number: u32) -> String {
    if !crate::i18n::english() {
        return number.to_string();
    }
    const WORDS: [&str; 13] =
        ["no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve"];
    WORDS.get(number as usize).map_or_else(|| number.to_string(), |word| (*word).to_string())
}

/// The two caps in a line, as the row of the switch says them: `Each agent may have up to six agents at work, one level down`. The number
/// counts the agents at work, and not the ones that are finished (fix92, t1: it said `start`, when every one that was started kept its place).
pub(super) fn caps_words(enabled: bool, levels: u32, each: u32) -> String {
    if !enabled {
        return tr!("Agents may not start other agents").to_string();
    }
    let agents = tr_n!(each, "{words} agent", "{words} agents", words = number_word(each));
    let level = tr_n!(levels, "{words} level", "{words} levels", words = number_word(levels));
    tr_f!("Each agent may have up to {agents} at work, {level} down", agents = agents, level = level)
}

/// What the row of the master switch says of it, with the switch on and off.
pub(super) fn remote_control_words(on: bool) -> &'static str {
    if on {
        tr!("On: the settings below stand as you set them.")
    } else {
        tr!("Off: no agent can start agents, bring a tab to the front, or be given Cursio's tools in a Thread, whatever the settings below say.")
    }
}

/// The words under `Agents may start agents`: its own, or that the master has shut it (`remote` is the master).
pub(super) fn caps_words_under(remote: bool, enabled: bool, levels: u32, each: u32) -> String {
    if remote { caps_words(enabled, levels, each) } else { tr!(SHUT_BY_MASTER).to_string() }
}

/// The words under `Let agents bring a tab to the front`: its own, or that the master has shut it.
pub(super) fn focus_words_under(remote: bool, on: bool) -> &'static str {
    if remote { focus_words(on) } else { tr!(SHUT_BY_MASTER) }
}

/// What the row of the switch for naming tabs says of it: what agents are asked, with the switch on and off. A name that a person typed is
/// said in both, since it is what a person wants to know before turning this on.
pub(super) fn name_tabs_words(on: bool) -> &'static str {
    if on {
        tr!("On: agents are asked to name their tab in two to four words. A name that you typed stays.")
    } else {
        tr!("Off: agents leave the names of your tabs alone. A name that you typed always stays.")
    }
}

/// What the row of one line of the note says (`build105`, t4): its title, what the line tells the agent, the name the switch has for a
/// script, and the words a search finds the row by.
pub(super) struct TellLineWords {
    pub title: &'static str,
    pub about: &'static str,
    pub probe: &'static str,
    pub search: &'static str,
}

/// The five lines, as their rows say them: each is told from the agent's side, as the note does.
pub(super) fn tell_line_words(line: Line) -> TellLineWords {
    match line {
        Line::Where => TellLineWords {
            title: tr!("Tell it where it is, in the note"),
            about: tr!("That it is in a Cursio pane, with other agents in the tab"),
            probe: "tell-where",
            search: "tell agents note line where pane tab location tell_where",
        },
        Line::Act => TellLineWords {
            title: tr!("Tell it how to act"),
            about: tr!("When it may start other agents, and the commands for it"),
            probe: "tell-act",
            search: "tell agents note line act how start message worker helper worktree commands tell_act",
        },
        Line::Plugins => TellLineWords {
            title: tr!("Tell it about plugins"),
            about: tr!("How to write a Cursio plugin"),
            probe: "tell-plugins",
            search: "tell agents note line plugins plugin rust guide tell_plugins",
        },
        Line::Pictures => TellLineWords {
            title: tr!("Tell it about pictures"),
            about: tr!("That a question it asks can show a picture"),
            probe: "tell-pictures",
            search: "tell agents note line pictures picture image question card tell_pictures",
        },
        Line::Sender => TellLineWords {
            title: tr!("Tell it who is writing"),
            about: tr!("That text from another agent is not your word"),
            probe: "tell-sender",
            search: "tell agents note line sender another agent text permission mark tell_sender",
        },
        // The sixth line has its own switch, above (`NAME_TABS`).
        Line::Name => TellLineWords { title: tr!(NAME_TABS), about: "", probe: "agents-name-tabs", search: "agents_name_tabs" },
    }
}

/// The words under the row of a line: what it tells, and while the note is off that it is said when the note is on (the row and the search's
/// table say it with this one function, so that they are kept equal).
pub(super) fn tell_line_about(line: Line, note_on: bool) -> String {
    let words = tell_line_words(line);
    if note_on { words.about.to_string() } else { tr_f!("{}. Said when the note is on", words.about) }
}

/// The switch of a line while the note is off (`fix405`): the library's own switch as it is drawn where it cannot be turned (the login item's is
/// one), in the box that the open one has and under the name that it has, so that a script finds it where it was. It shows the key as the file has
/// it, takes no Tab stop, and the library keeps it inert and keeps a press from the row. It is no `Switched`, so the row has no press of its own.
fn shut_switch(probe: &'static str, on: bool) -> impl IntoElement + 'static {
    named(
        controls::hit_box(probe, SWITCH).child(Switch::new(SharedString::from(format!("{probe}-switch"))).checked(on).disabled(true)),
        move || probe.to_string(),
    )
}

/// What a press on the switch of a line picks: its own key and nothing else.
fn tell_line_pick(line: Line) -> fn(bool) -> Pick {
    match line {
        Line::Where => |on| Pick::TellLine(Line::Where, on),
        Line::Act => |on| Pick::TellLine(Line::Act, on),
        Line::Plugins => |on| Pick::TellLine(Line::Plugins, on),
        Line::Pictures => |on| Pick::TellLine(Line::Pictures, on),
        Line::Sender => |on| Pick::TellLine(Line::Sender, on),
        Line::Name => Pick::AgentsNameTabs,
    }
}

/// What the row of the switch for bringing a tab to the front says of it: what an agent can do with a tab, with the switch on and off.
pub(super) fn focus_words(on: bool) -> &'static str {
    if on {
        tr!("On: an agent can bring a tab to the front when it asks to.")
    } else {
        tr!("Off: an agent can open a tab, and you get a note with a Go button; it never moves you.")
    }
}

impl SettingsView {
    /// The rows of the Agents page for this, in two lists. The first is the rows of the card of the page for every agent (`everyone`), what holds for all of them and is changed now and then: the
    /// switch of the note that an agent is told at the start of a session, whether agents name their tabs, whether they may control Cursio and, under that master, whether they may start agents and
    /// bring a tab to the front, and where a helper opens and when its tab closes. The second is the rows that stand behind the fold, More: the five lines of that note, each its own switch, and the
    /// three caps on agents that start agents and on the Threads that work at once. Each row has its control.
    pub(super) fn teach_rows(&self, cx: &mut Context<Self>) -> (Vec<Item>, Vec<Item>) {
        let theme = self.theme;
        let orchestration = &self.config.orchestration;
        let (enabled, levels, each) = (orchestration.enabled, orchestration.max_depth, orchestration.max_children);
        let on = self.switch("agents-may-start", enabled, Pick::AgentsMayStartAgents, cx);
        let may_focus = self.config.agents_may_focus;
        let focus_switch = self.switch("agents-may-focus", may_focus, Pick::AgentsMayFocus, cx);
        let remote = self.config.remote_control;
        let remote_switch = self.switch("remote-control", remote, Pick::RemoteControl, cx);
        // While the master is off the two switches that it shuts say `Off` and are not pressed: a press would write a key that nothing reads
        // while it is off (`Config::settled`), and a switch that goes back by itself is a riddle. The master's own press gives them back.
        let shut = || div().flex_none().text_size(px(13.0)).text_color(theme.text_dim).child(tr!("Off"));
        let tell_switch = self.switch("tell-agents", self.config.tell_agents, Pick::TellAgents, cx);
        let name_tabs = self.config.agents_name_tabs;
        let name_tabs_switch = self.switch("agents-name-tabs", name_tabs, Pick::AgentsNameTabs, cx);
        let levels_stepper = self.stepper_walk(
            "agent-levels",
            levels.to_string(),
            Some(Pick::AgentLevels(levels)),
            (levels > LEVELS.0).then(|| Pick::AgentLevels(levels - 1)),
            (levels < LEVELS.1).then(|| Pick::AgentLevels(levels + 1)),
            Some(number_drag::Walk::new(f64::from(levels), number_drag::Step::whole(1.0), (f64::from(LEVELS.0), f64::from(LEVELS.1)), |count| Pick::AgentLevels(count as u32))),
            cx,
        );
        let each_stepper = self.stepper_walk(
            "agent-each",
            each.to_string(),
            Some(Pick::AgentsEach(each)),
            (each > EACH.0).then(|| Pick::AgentsEach(each - 1)),
            (each < EACH.1).then(|| Pick::AgentsEach(each + 1)),
            Some(number_drag::Walk::new(f64::from(each), number_drag::Step::whole(1.0), (f64::from(EACH.0), f64::from(EACH.1)), |count| Pick::AgentsEach(count as u32))),
            cx,
        );
        // The most Threads that work at once on this computer (`max_working_threads`): off until a person sets a number. It is the count of every Thread of this
        // computer, a row of its own beside the cap on what one agent starts, and it is not shut by the master switch of the agents that start agents.
        let working = self.config.max_working_threads();
        let working_stepper = self.stepper(
            "work-limit",
            work_limit_shown(working),
            Some(Pick::MostWorking(working)),
            working.map(|most| Pick::MostWorking((most > WORKING.0).then(|| most - 1))),
            working.map_or(Some(WORKING.0), |most| (most < WORKING.1).then(|| most + 1)).map(|most| Pick::MostWorking(Some(most))),
            cx,
        );
        // Where a helper opens (`helpers_open`): in a tab of its own under its Manager's row, or beside the Manager in its tab.
        let helpers_open = orchestration.helpers_open;
        let helpers_control = self.segments(
            "helpers-open",
            &[(tr!("In tabs"), HelpersOpen::Tab), (tr!("Beside the Manager"), HelpersOpen::Beside)],
            helpers_open,
            Pick::HelpersOpen,
            cx,
        );
        // How long the tab of a helper that has finished stays (`helpers_close`): never, or one of three times, which is four words and so a select.
        let helpers_close = orchestration.helpers_close;
        let helpers_close_control = self.segments(
            "helpers-close",
            &[
                (tr!("Never"), HelpersClose::Never),
                (tr!("After 5 minutes"), HelpersClose::After5),
                (tr!("After 30 minutes"), HelpersClose::After30),
                (tr!("After an hour"), HelpersClose::After60),
            ],
            helpers_close,
            Pick::HelpersClose,
            cx,
        );
        let card = vec![
            self.row_told(
                tr!(TELL_AGENTS),
                Some((SharedString::from(tell_agents_words(self.config.tell_agents)), theme.text_dim)),
                "tell agents hint session start cursio",
                tell_switch,
            ),
            self.row_told(
                tr!(NAME_TABS),
                Some((SharedString::from(name_tabs_words(name_tabs)), theme.text_dim)),
                NAME_TABS_WORDS,
                name_tabs_switch,
            ),
            self.row_told(
                tr!(REMOTE_CONTROL),
                Some((SharedString::from(remote_control_words(remote)), theme.text_dim)),
                REMOTE_CONTROL_WORDS,
                remote_switch,
            ),
            if remote {
                self.row_told(
                    tr!("Agents may start agents"),
                    Some((SharedString::from(caps_words(enabled, levels, each)), theme.text_dim)),
                    START_AGENTS_WORDS,
                    on,
                )
            } else {
                self.row_told(tr!("Agents may start agents"), Some((SharedString::from(tr!(SHUT_BY_MASTER)), theme.text_dim)), START_AGENTS_WORDS, shut())
            },
            if remote {
                self.row_told(
                    tr!("Let agents bring a tab to the front"),
                    Some((SharedString::from(focus_words(may_focus)), theme.text_dim)),
                    BRING_FRONT_WORDS,
                    focus_switch,
                )
            } else {
                self.row_told(tr!("Let agents bring a tab to the front"), Some((SharedString::from(tr!(SHUT_BY_MASTER)), theme.text_dim)), BRING_FRONT_WORDS, shut())
            },
            self.row_told(
                tr!(HELPERS_OPEN),
                Some((SharedString::from(helpers_open_words(helpers_open)), theme.text_dim)),
                HELPERS_OPEN_WORDS,
                helpers_control,
            ),
            self.row_told(
                tr!(HELPERS_CLOSE),
                Some((SharedString::from(helpers_close_words(helpers_close)), theme.text_dim)),
                HELPERS_CLOSE_WORDS,
                helpers_close_control,
            ),
        ];
        // The five lines of the note, each its own switch (`build105`, t4): all on is the note as it always was.
        let mut more: Vec<Item> = Line::SWITCHED.into_iter().map(|line| self.tell_line_row(line, self.config.tell_agents, cx)).collect();
        more.extend([
            self.row(
                tr!("Levels down"),
                tr!("One is an agent and the agents it started"),
                "teach orchestration depth levels nested grandchildren cap limit",
                levels_stepper,
            ),
            self.row(
                tr!("Agents each"),
                tr!("How many an agent may have at work at once; finished ones are not counted"),
                "teach orchestration children each at once cap limit",
                each_stepper,
            ),
            self.row(work_limit_title(), work_limit_about(), WORK_LIMIT_WORDS, working_stepper),
        ]);
        (card, more)
    }

    /// The row of one of the five lines of the note: a switch under the note's own, saying what the line tells. While the note is off no line
    /// is said, so the switch is shut (`shut_switch`: a press on it or on the words of the row writes nothing, and it still shows its key as the
    /// file has it), and the row says that the line is said when the note is on, so a person is not left to wonder why a switch that is on tells
    /// nothing; the note's own row says what to do (`tell_agents_words`). With the note on the row is as it was.
    fn tell_line_row(&self, line: Line, note_on: bool, cx: &mut Context<Self>) -> Item {
        let words = tell_line_words(line);
        let about = Some((SharedString::from(tell_line_about(line, note_on)), self.theme.text_dim));
        if note_on {
            let switch = self.switch(words.probe, self.config.tells(line), tell_line_pick(line), cx);
            self.row_told(words.title, about, words.search, switch)
        } else {
            self.row_told(words.title, about, words.search, shut_switch(words.probe, self.config.tells(line)))
        }
    }

    /// What the page says of the note at the start of a session and of the tabs that agents bring forward, for tests.
    pub(super) fn teach_describe(&self) -> String {
        if self.page != Page::Agents {
            return String::new();
        }
        format!(
            "  tell agents: {}\n  agents may focus: {}\n  agents name tabs: {}\n  remote control: {}\n  helpers open: {}\n  work limit: {}\n  helpers close: {}\n",
            if self.config.tell_agents { "on" } else { "off" },
            if self.config.agents_may_focus { "on" } else { "off" },
            if self.config.agents_name_tabs { "on" } else { "off" },
            if self.config.remote_control { "on" } else { "off" },
            self.config.orchestration.helpers_open.word(),
            self.config.max_working_threads().map_or_else(|| "off".to_string(), |most| most.to_string()),
            self.config.orchestration.helpers_close.word(),
        )
    }

    /// The Agents page at what Cursio is in an agent: what the palette's Teach My Agents About Cursio asks for. The frame is on the page of an agent, so the page is of the agent that was shown last
    /// (the first of the list where none was), and the frame is lit a moment, as when a search is gone to it.
    pub fn show_teach(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.go(Page::Agents, window, cx);
        self.agent_page_for_row(tr!(catalogue_page::CURSIO_IN), window, cx);
        window.focus(&self.focus, cx);
        self.flash_cursio_frame(cx);
    }

    /// The frame `Cursio in <Agent>` of the Agents page is lit for a moment, as when a search is gone to it (`show_teach`).
    pub(super) fn flash_cursio_frame(&mut self, cx: &mut Context<Self>) {
        self.flash_epoch = self.flash_epoch.wrapping_add(1);
        let epoch = self.flash_epoch;
        self.flash = Some(Flash::new(Page::Agents, tr!(catalogue_page::CURSIO_IN), epoch));
        self._flash_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FLASH).await;
            let _ = this.update(cx, |this, cx| {
                this.flash = None;
                cx.notify();
            });
        }));
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::super::agents_page::{Places, Setup, setup_of};
    use super::*;

    #[test]
    fn the_switch_of_the_note_names_the_note_and_not_the_whole_of_teaching() {
        // The switch is the note at the start of a session, which is half of what teaching does: it names that, and not the whole.
        assert!(!TELL_AGENTS.contains("Cursio") && !TELL_AGENTS.to_lowercase().contains("teach"), "{TELL_AGENTS}");
    }

    #[test]
    fn teaching_and_taking_back_are_the_library_commands_for_the_one_skill_and_each_agent() {
        assert_eq!(args(false, &[Who::Claude, Who::Codex]), ["install", "cursio", "--agent", "claude", "--agent", "codex"]);
        assert_eq!(args(true, &[Who::Pi]), ["uninstall", "cursio", "--agent", "pi"]);
        // The command line takes it as it is given: the skill is the built-in one, and it needs no `skill` word before it.
        assert!(crate::library::is_builtin_skill(SKILL));
    }

    #[test]
    fn the_caps_are_said_in_words_and_off_says_so() {
        // Mended to the new fact (fix92, t1): the number counts the agents at work, so it says `at work` where it said `start`.
        assert_eq!(caps_words(true, 1, 6), "Each agent may have up to six agents at work, one level down");
        assert_eq!(caps_words(true, 2, 1), "Each agent may have up to one agent at work, two levels down");
        assert_eq!(caps_words(true, 3, 12), "Each agent may have up to twelve agents at work, three levels down");
        assert_eq!(caps_words(true, 1, 13), "Each agent may have up to 13 agents at work, one level down");
        assert_eq!(caps_words(false, 1, 6), "Agents may not start other agents");
        // The steppers stay inside what the server can be asked for.
        assert!(LEVELS.0 >= 1 && EACH.0 >= 1 && LEVELS.1 >= LEVELS.0 && EACH.1 >= EACH.0);
    }

    #[test]
    fn the_row_for_tabs_that_agents_bring_forward_says_what_each_state_lets_an_agent_do() {
        assert_eq!(focus_words(false), "Off: an agent can open a tab, and you get a note with a Go button; it never moves you.");
        assert_eq!(focus_words(true), "On: an agent can bring a tab to the front when it asks to.");
    }

    #[test]
    fn what_a_run_said_is_a_line_each_and_what_went_wrong_is_marked() {
        let said = Said {
            out: "Claude Code: linked ~/.claude/skills/cursio\n\n! Codex: cursio: it is a folder of its own\n".to_string(),
            err: "cursio library: unknown agent `x`\n".to_string(),
        };
        assert_eq!(
            said_lines(&said),
            [
                ("Claude Code: linked ~/.claude/skills/cursio".to_string(), false),
                ("Codex: cursio: it is a folder of its own".to_string(), true),
                ("unknown agent `x`".to_string(), true),
            ]
        );
    }

    #[test]
    fn teaching_links_the_skill_and_adds_the_session_hook_and_remove_takes_only_cursios_away() {
        if !crate::testkit::links::allowed() { return; }
        let dir = std::env::temp_dir().join(format!("cursio-teach-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let folders = Folders::under(&dir);
        std::fs::create_dir_all(&folders.claude).unwrap();
        std::fs::create_dir_all(&folders.codex).unwrap();
        std::fs::create_dir_all(&folders.cursor).unwrap();
        std::fs::create_dir_all(&folders.opencode).unwrap();
        std::fs::create_dir_all(&folders.omp).unwrap();
        std::fs::create_dir_all(&folders.pi).unwrap();
        // Pre-populate a user hook in Claude's settings.json to verify Remove leaves it untouched.
        let claude_settings = folders.claude.join("settings.json");
        std::fs::write(
            &claude_settings,
            r#"{"hooks":{"SessionStart":[{"hooks":[{"type":"command","command":"echo custom-user-hook"}]}]}}"#,
        )
        .unwrap();

        let library = Library::at(dir.join("library"));
        let all_six = [Who::Claude, Who::Codex, Who::Cursor, Who::OpenCode, Who::Omp, Who::Pi];
        let lines = teach_apply(&library, &folders, false, &all_six);
        assert!(lines.iter().all(|(_, bad)| !*bad), "{lines:?}");

        for who in all_six {
            let link = folders.skills_dir(who).unwrap().join(SKILL);
            if who == Who::OpenCode {
                // OpenCode reads Claude Code's folder of skills too (b3968): while Claude Code's link stands it is given none of its own, and the library notes that it was given the skill.
                assert!(std::fs::symlink_metadata(&link).is_err(), "{who:?}: no link of its own while Claude Code's stands");
                assert!(
                    library_skills::chips(&library, &folders, SKILL).contains(&(Who::OpenCode, Has::Installed)),
                    "{who:?}: the skill is noted as given by Claude Code's link"
                );
                continue;
            }
            assert!(
                std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink(),
                "{who:?}: expected symlink at {}",
                link.display()
            );
            assert!(link.join("SKILL.md").is_file(), "{who:?}: expected SKILL.md via symlink");
        }

        // How each stands afterwards, as the Set up switch of its row reads it: the hooks the skill's step puts in are those of the agents that
        // take the hint; the extension of pi and OpenCode is not part of what a skill is taught with.
        let places = Places::under(&dir);
        let setup = |agent: welcome::Agent| setup_of(&places.look(agent));
        assert_eq!(setup(welcome::Agent::Claude), Setup::On);
        assert_eq!(setup(welcome::Agent::Codex), Setup::On);
        assert_eq!(setup(welcome::Agent::Cursor), Setup::On);
        assert_eq!(setup(welcome::Agent::OpenCode), Setup::Part(vec!["status"]));
        assert_eq!(setup(welcome::Agent::Omp), Setup::On);
        assert_eq!(setup(welcome::Agent::Pi), Setup::Part(vec!["status"]));

        // Backup was written when modifying existing Claude settings.json.
        assert!(folders.claude.join("settings.json.cursio-backup").is_file());

        // Remove on Claude, Cursor and OpenCode removes their skill links and Cursio's hooks, leaving the user's hook
        // intact and leaving Codex, omp and pi untouched.
        let remove_lines = teach_apply(&library, &folders, true, &[Who::Claude, Who::Cursor, Who::OpenCode]);
        assert!(remove_lines.iter().all(|(_, bad)| !*bad), "{remove_lines:?}");

        assert_eq!(setup(welcome::Agent::Claude), Setup::Off);
        assert_eq!(setup(welcome::Agent::Cursor), Setup::Off);
        assert_eq!(setup(welcome::Agent::OpenCode), Setup::Off);
        assert_eq!(setup(welcome::Agent::Codex), Setup::On);
        assert_eq!(setup(welcome::Agent::Omp), Setup::On);
        assert_eq!(setup(welcome::Agent::Pi), Setup::Part(vec!["status"]));
        for removed in [Who::Claude, Who::Cursor, Who::OpenCode] {
            let link = folders.skills_dir(removed).unwrap().join(SKILL);
            assert!(std::fs::symlink_metadata(&link).is_err(), "{removed:?}: symlink should be gone");
        }
        for kept in [Who::Codex, Who::Omp, Who::Pi] {
            let link = folders.skills_dir(kept).unwrap().join(SKILL);
            assert!(link.join("SKILL.md").is_file(), "{kept:?}: symlink should remain intact");
        }

        let after_claude = std::fs::read_to_string(&claude_settings).unwrap();
        assert!(after_claude.contains("echo custom-user-hook"), "{after_claude}");
        assert!(!after_claude.contains("CURSIO_BIN"), "{after_claude}");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod language_tests;

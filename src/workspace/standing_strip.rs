//! The standing agents at the foot of the tab list: ONE quiet line for each agent that an Automation starts by itself (an `agent` in a `[[schedule]]`, the thing that the palette's `New standing
//! agent` writes), between the rows of the tabs and the strip of the limits, which it is made like (`list_limits`): the agent's flat mark and the words `Talk to NAME`. A press goes to the newest
//! Thread that a run of the Automation began and that is still open in this window, and where there is none it starts a new Thread of the same agent in the folder the Automation works in
//! (`talk_to_standing_agent`); the words of the Automation's own line, what it is for, are the tip.
//!
//! WHEN IT IS THERE is a rule as plain data (`plan`), so that it is tested without a window: only for an Automation whose agent word names an agent that Cursio knows (a word that is none runs as a
//! command, `schedule_agent_word`), never in the window of another computer (the Automations are this Mac's), and at most `MOST` lines, in the order the file has them. The strip is as tall as its
//! lines (`height`) and takes nothing where there is no line, so nothing of the list moves for a person who has no such Automation.

use super::list_limits::{LINE, TOP, WORDS, mark_of};
use super::sidebar::FOOT_SIDE;
use super::*;
use crate::catalogue::{self, Kind as EntryKind};
use crate::config::{ScheduleConfig, rig_held};
use crate::design::{self, Form, Tone};
use crate::open_door::Said;
use crate::vendors;

/// How many standing agents the strip names: the first of them in the order of the file. A person who has more finds the rest in the bar's list of Automations.
pub(super) const MOST: usize = 3;

/// One line of the strip: an Automation that starts an agent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    /// The Automation's name: what a press talks to, and what the panes of its runs are named after.
    pub name: String,
    /// The agent's name as the marks of the list say it (`Claude Code`), which the flat mark is found by.
    pub who: &'static str,
    /// What the person wrote that it is for, when they did: the tip of the line.
    pub about: Option<String>,
}

/// The rule: a line for each Automation of this Mac that starts an agent that Cursio knows, in the order of the file, the first `MOST` of them. An Automation that is switched off has its line as
/// well, for it can be talked to; one that starts a program, whose word is no agent, or that runs on another computer (its panes are there), has none.
pub(super) fn plan(schedules: &[ScheduleConfig]) -> Vec<Line> {
    schedules
        .iter()
        .filter(|schedule| schedule.machine_name().is_none())
        .filter_map(|schedule| {
            let who = vendors::by_name(schedule.agent_name()?)?.spec().display_name;
            Some(Line { name: schedule.name.clone(), who, about: schedule.about_text().map(str::to_string) })
        })
        .take(MOST)
        .collect()
}

/// How tall the strip is for `lines` lines of it: nothing where there are none.
pub(super) fn height(lines: usize) -> f32 {
    if lines == 0 { 0.0 } else { TOP + lines as f32 * LINE }
}

impl Workspace {
    /// The lines the foot has in this frame: none in the window of another computer, whose list is not of this Mac's Automations.
    pub(super) fn standing_lines(&self) -> Vec<Line> {
        if self.machine.is_some() { Vec::new() } else { plan(&self.config.schedules.list) }
    }

    /// The strip over the limits: a line for each of `lines`, named `side-standing` and, for each Automation, `side-standing-NAME`. None where there is no line, and then no name is left behind.
    pub(super) fn standing_strip(&self, lines: &[Line], cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        if lines.is_empty() {
            return None;
        }
        let theme = self.theme;
        let rows: Vec<gpui_kit::AnyElement> = lines
            .iter()
            .map(|line| {
                let stem = format!("side-standing-{}", probe::slug(&line.name, || "agent".to_string()));
                let words = tr_f!("Talk to {name}", name = line.name);
                let tip = line.about.clone().unwrap_or_else(|| tr!("Opens its latest Thread, or starts a new one in its folder").to_string());
                let name = line.name.clone();
                let row = div()
                    .id(SharedString::from(stem.clone()))
                    .w_full()
                    .h(px(LINE))
                    .flex()
                    .items_center()
                    .gap(px(design::SM))
                    .shaped(Form::Control)
                    .cursor_pointer()
                    .map(|row| crate::controls::fade_fill(row, design::hover(&theme, Tone::Ground)))
                    .child(mark_of(line.who, theme))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(WORDS)).text_color(theme.text_dim).child(SharedString::from(words.clone())))
                    .tooltip(widgets::tip_with(words, tip, theme))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        this.talk_to_standing_agent(&name, window, cx);
                    }));
                probe::named(row, move || stem).into_any_element()
            })
            .collect();
        let strip = div().flex_none().w_full().px(px(FOOT_SIDE)).pt(px(TOP)).flex().flex_col().children(rows);
        Some(probe::named(strip, || "side-standing".to_string()).into_any_element())
    }

    /// Talks to the standing agent that the Automation `name` starts: the newest Thread that a run of it began and that is still in this window comes to the front, and where there is none a new
    /// Thread of its agent opens in the folder it works in (the folder of the pane in front where it names none, or none that is there). What is said back is what happened. An Automation that
    /// is not in the file any more, whose agent cannot be started as a Thread here, or whose Thread did not open, opens nothing and says so in the corner of the pane in front.
    pub(super) fn talk_to_standing_agent(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) -> Said {
        if let Some(pane) = self.newest_pane_of_automation(name)
            && matches!(self.go_to_pane(pane, window, cx), Said::Went)
        {
            return Said::Went;
        }
        let held = rig_held(name);
        let Some(schedule) = self.config.schedules.list.iter().find(|one| rig_held(&one.name) == held).cloned() else {
            return self.standing_cannot(name, cx);
        };
        let Some(vendor) = schedule.agent_name().and_then(vendors::by_name) else {
            return self.standing_cannot(name, cx);
        };
        let merged = catalogue::merged(&self.config);
        let dirs = crate::agents::search_dirs_within();
        let Some(entry) = merged
            .entries
            .iter()
            .find(|entry| entry.kind == EntryKind::Acp && vendors::by_name(&entry.name) == Some(vendor) && catalogue::standing(entry, &dirs, &self.found).can_start())
            .cloned()
        else {
            return self.standing_cannot(name, cx);
        };
        let home = crate::procinfo::home();
        let folder = schedule
            .project_dir()
            .map(|dir| PathBuf::from(crate::worktree::expand(dir, home.as_deref())))
            .filter(|dir| super::project_follow::folder_asked(dir) == Some(true));
        let cwd = folder.or_else(|| self.current_directory(cx));
        let line = entry.start_line_with_starts(&self.config);
        match self.start_thread_tab(cwd, &entry, line, window, cx) {
            Some(_) => Said::Opened,
            None => self.standing_cannot(name, cx),
        }
    }

    /// The corner of the pane in front says that nothing opened for the standing agent `name`, and that is what is answered.
    fn standing_cannot(&mut self, name: &str, cx: &mut Context<Self>) -> Said {
        let words = tr_f!("{name} cannot be started as a Thread here, so nothing was opened", name = name);
        self.say_here(words.clone(), true, cx);
        Said::Refused(words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The schedules of a config written as `text`.
    fn schedules(text: &str) -> Vec<ScheduleConfig> {
        crate::config::Config::parse(text).unwrap().schedules.list
    }

    /// One `[[schedule]]` of the given kind of work: `work` is the line that says what it starts.
    fn entry(name: &str, work: &str) -> String {
        format!("[[schedule]]\nname = \"{name}\"\nwhen = 'every 2h'\n{work}\n\n")
    }

    #[test]
    fn only_an_automation_that_starts_an_agent_that_cursio_knows_has_a_line_and_its_tip_is_what_it_is_for() {
        let text = [
            "[[schedule]]\nname = \"reviewer\"\nwhen = 'daily 09:00'\nagent = \"claude\"\nprompt = \"review my pull requests\"\nabout = \"Reads the open pull requests\"\n\n".to_string(),
            entry("backup", "command = \"true\""),
            entry("typo", "agent = \"claudee\""),
            entry("triage", "agent = \"codex --model gpt\"\nenabled = false"),
        ]
        .concat();
        let lines = plan(&schedules(&text));
        let names: Vec<&str> = lines.iter().map(|line| line.name.as_str()).collect();
        assert_eq!(names, ["reviewer", "triage"], "a program and a word that no card names are no standing agent; one that is switched off is one that can be talked to");
        assert_eq!(lines[0].who, vendors::by_name("claude").unwrap().spec().display_name);
        assert_eq!(lines[1].who, vendors::by_name("codex").unwrap().spec().display_name);
        assert_eq!(lines[0].about.as_deref(), Some("Reads the open pull requests"));
        assert_eq!(lines[1].about, None, "an Automation with no line of what it is for has the tip that says what a press does");
    }

    #[test]
    fn no_automation_that_starts_an_agent_is_no_line_and_no_room() {
        assert!(plan(&[]).is_empty());
        assert!(plan(&schedules(&entry("backup", "command = \"true\""))).is_empty());
        assert_eq!(height(0), 0.0, "nothing of the list moves for a person who has none");
    }

    #[test]
    fn the_strip_names_the_first_few_in_the_order_of_the_file_and_is_as_tall_as_its_lines() {
        let text: String = (1..=5).map(|n| entry(&format!("bot-{n}"), "agent = \"claude\"")).collect();
        let lines = plan(&schedules(&text));
        let names: Vec<&str> = lines.iter().map(|line| line.name.as_str()).collect();
        assert_eq!(names, ["bot-1", "bot-2", "bot-3"], "the first {MOST} in the order they are written");
        assert_eq!(lines.len(), MOST);
        assert_eq!(height(2), height(1) + LINE);
        assert!(height(1) > 0.0);
    }
}

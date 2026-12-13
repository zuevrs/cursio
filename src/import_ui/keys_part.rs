//! The second part of the dialog that brings another terminal's settings along: the KEYS those terminals left (tmux, zellij, kitty, Herdr, WezTerm,
//! Alacritty, Ghostty, iTerm2), each read for the command of Cursio's that does the same. It lists, for each terminal found, the keys that have a
//! command (their key, then Cursio's command and the key it would be), apart and quiet the keys that have none and why, and one button, `Add these
//! keys`, that writes them into `[keys]`. A key a person has set already is never replaced, and its row says so. The files are read in the
//! background when the dialog opens (they are only read: no program is run), and read again after the keys are added.
//!
//! What is read and decided is `import::keys_cli` and `keymap::keys_apply`; this file is how it looks.

use super::{ImportEvent, ImportView, tail};
use crate::import::keys_agent::{self, AgentChoice};
use crate::keymap::keys_apply::{self, Judged};
use crate::import::keys_cli::{self, Block};
use crate::import::{KeyFound, KeyPlan, KeyRead};
use crate::keymap::chord::Chord;
use crate::keymap::edit::Token;
use crate::keymap::table::row_of;
use crate::probe::named;
use crate::widgets::{self, Kind};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{ClickEvent, Context, Div, InteractiveElement as _, ParentElement, SharedString, StatefulInteractiveElement as _, Styled, div, px, relative};
use std::path::PathBuf;
use crate::design::{Form, Shaped, Surface as _};

/// The cell that holds their key: 124 points wide in a wide dialog, and no more than a third of the row in a narrow one, so that Cursio's command beside
/// it keeps room to be read (the key itself wraps at its spaces).
fn key_cell(colour: gpui_kit::Hsla, size: f32, key: String) -> Div {
    div().flex_none().w(px(124.0)).max_w(relative(0.34)).text_size(px(size)).text_color(colour).child(SharedString::from(key))
}

/// The most keys of one file that the dialog lists in each of its two lists; the rest are counted. A file has at most `MOST_KEYS` plans, and a list
/// of that many is no help to anybody.
const MOST_LISTED: usize = 200;

/// What was read, and what each key comes to for the keys as the config has them.
struct Loaded {
    blocks: Vec<Block>,
    judged: Judged,
    /// The prefix that the keys after it follow once they are added: the config's own, or the one that is set with them.
    prefix: Option<Chord>,
    /// The `keymap_prefix` that the config has, where it has one: the agent is told of it.
    config_prefix: Option<String>,
}

/// What the last click on `Add these keys` did.
enum Outcome {
    Added { count: usize, rows: usize, config: PathBuf, backup: Option<PathBuf>, prefix: Option<String> },
    Nothing,
    Failed(String),
}

/// The keys part of the dialog: what it was told to look at, what it read, and what the last click did.
#[derive(Default)]
pub(super) struct KeysState {
    /// The config that is read and written, where it is not the one Cursio reads (a test gives its own).
    pub(super) config_file: Option<PathBuf>,
    found: Vec<KeyFound>,
    /// Whether the files are being read now (a test waits for it to end).
    pub(super) reading: bool,
    /// The agents that can be handed the rest, the one used last first (the window tells the dialog when it opens it).
    pub(super) agents: Vec<AgentChoice>,
    /// Whether the choice of an agent (or what stands in its place when there is none) is open.
    pub(super) choosing: bool,
    /// How many reads were asked for: an answer that is not of the last one is not wanted any more.
    asked: u64,
    loaded: Option<Loaded>,
    outcome: Option<Outcome>,
}

/// Reads the files and works out what each key comes to for the config at `config_file` as it is now.
fn load(found: Vec<KeyFound>, config_file: &std::path::Path) -> Loaded {
    let blocks = keys_cli::read_all(&found);
    let (config, _) = crate::config::Config::load_from(config_file);
    let reads: Vec<&KeyRead> = blocks.iter().filter_map(|block| block.read.as_ref().ok()).collect();
    let judged = keys_apply::judge(&reads, &config.keys);
    let prefix = judged.brought.prefix.as_deref().or(config.keys.prefix.as_deref()).and_then(Chord::parse);
    Loaded { blocks, judged, prefix, config_prefix: config.keys.prefix.clone() }
}

impl KeysState {
    /// The config that is read and written.
    fn config_file(&self) -> PathBuf {
        self.config_file.clone().unwrap_or_else(crate::config::config_path)
    }
}

impl ImportView {
    /// Tells the dialog which files of keys there are on this computer and reads them in the background.
    pub fn read_keys(&mut self, found: Vec<KeyFound>, cx: &mut Context<Self>) {
        self.keys.found = found;
        self.reload_keys(cx);
    }

    fn reload_keys(&mut self, cx: &mut Context<Self>) {
        if self.keys.found.is_empty() {
            cx.notify();
            return;
        }
        self.keys.asked += 1;
        let asked = self.keys.asked;
        self.keys.reading = true;
        let found = self.keys.found.clone();
        let config_file = self.keys.config_file();
        cx.spawn(async move |this, cx| {
            // On the background executor, as the look's file is read (`read_source`): the window does not wait for it, and a test steps it.
            let loaded = cx.background_executor().spawn(async move { load(found, &config_file) }).await;
            let _ = this.update(cx, |this, cx| this.keys_heard(asked, loaded, cx));
        })
        .detach();
        cx.notify();
    }

    fn keys_heard(&mut self, asked: u64, loaded: Loaded, cx: &mut Context<Self>) {
        if asked != self.keys.asked {
            return;
        }
        self.keys.reading = false;
        self.keys.loaded = Some(loaded);
        cx.notify();
    }

    /// How many keys the button would add.
    fn keys_to_add(&self) -> usize {
        self.keys.loaded.as_ref().map_or(0, |loaded| loaded.judged.brought.added())
    }

    /// Whether the button is there: something to add, nothing being read, and not added already.
    fn can_add_keys(&self) -> bool {
        !self.keys.reading && self.keys_to_add() > 0 && !matches!(self.keys.outcome, Some(Outcome::Added { .. }))
    }

    /// Tells the dialog which agents can be handed the rest of the keys.
    pub fn set_agents(&mut self, agents: Vec<AgentChoice>, cx: &mut Context<Self>) {
        self.keys.agents = agents;
        cx.notify();
    }

    /// Whether the person's own agent can be asked to finish: a file was read and had keys in it, whatever they come to (the agent can do what the
    /// plan does not, with the person reading the file before it is saved).
    fn can_ask_agent(&self) -> bool {
        !self.keys.reading
            && self.keys.loaded.as_ref().is_some_and(|loaded| loaded.blocks.iter().any(|block| block.read.as_ref().is_ok_and(|read| !read.plans.is_empty())))
    }

    /// The text that the agent is given, as the dialog shows it before anything is sent.
    pub(super) fn agent_brief(&self) -> Option<String> {
        let loaded = self.keys.loaded.as_ref()?;
        Some(keys_agent::brief(&loaded.blocks, &self.keys.config_file(), loaded.config_prefix.as_deref()))
    }

    /// The button that hands the rest to an agent opens the choice, and closes it again.
    fn toggle_agent_choice(&mut self, cx: &mut Context<Self>) {
        if self.can_ask_agent() {
            self.keys.choosing = !self.keys.choosing;
            cx.notify();
        }
    }

    /// An agent was chosen: the window is asked to start it. Nothing is written here; what the agent writes it writes in the pane, and the person
    /// reads the file before it is saved.
    pub(super) fn ask_agent(&mut self, ix: usize, cx: &mut Context<Self>) {
        let (Some(agent), Some(brief)) = (self.keys.agents.get(ix).cloned(), self.agent_brief()) else {
            return;
        };
        if !self.can_ask_agent() {
            return;
        }
        self.keys.choosing = false;
        cx.emit(ImportEvent::AskAgent { command: agent.command, brief });
        cx.notify();
    }

    /// Writes the keys into `[keys]`: only after the click, only what the plan says, and never over a command that the person gave keys to.
    pub(super) fn add_keys(&mut self, cx: &mut Context<Self>) {
        if !self.can_add_keys() {
            return;
        }
        let Some(loaded) = &self.keys.loaded else { return };
        let config = self.keys.config_file();
        // The config is read again here: it may have changed since the files were read (another window, an agent, a hand), and what is written is
        // judged against what it says now, so that a row that the person set in the meantime is never replaced by one that was worked out before.
        let (now, _) = crate::config::Config::load_from(&config);
        let reads: Vec<&KeyRead> = loaded.blocks.iter().filter_map(|block| block.read.as_ref().ok()).collect();
        let brought = keys_apply::judge(&reads, &now.keys).brought;
        let (count, rows, prefix) = (brought.added(), brought.rows.len(), brought.prefix.clone());
        match keys_apply::write_in(&config, &brought) {
            Ok(crate::install::Wrote::Changed { backup }) => {
                self.keys.outcome = Some(Outcome::Added { count, rows, config, backup, prefix });
                cx.emit(ImportEvent::Changed);
                self.reload_keys(cx);
            }
            Ok(crate::install::Wrote::Nothing) => self.keys.outcome = Some(Outcome::Nothing),
            Err(problem) => self.keys.outcome = Some(Outcome::Failed(problem)),
        }
        cx.notify();
    }

    /// What the keys part says, for tests and scripts.
    pub(super) fn keys_describe(&self) -> String {
        let mut out = String::new();
        if self.keys.found.is_empty() {
            out.push_str("  keys: none found\n");
            return out;
        }
        let Some(loaded) = &self.keys.loaded else {
            out.push_str("  keys: reading\n");
            return out;
        };
        let mut ok = 0;
        for block in &loaded.blocks {
            out.push_str(&format!("  keys: {} ({})\n", block.source.word(), crate::install::shown(&block.path)));
            let read = match &block.read {
                Ok(read) => read,
                Err(problem) => {
                    out.push_str(&format!("    problem: {problem}\n"));
                    continue;
                }
            };
            let fates = &loaded.judged.fates[ok];
            ok += 1;
            if let Some(prefix) = &read.prefix {
                match (&prefix.word, &prefix.why) {
                    (Some(word), _) => out.push_str(&format!("    prefix: {} -> {word}\n", prefix.found.key)),
                    (None, why) => out.push_str(&format!("    prefix: {} left: {}\n", prefix.found.key, why.as_deref().unwrap_or_default())),
                }
            }
            for (plan, fate) in read.plans.iter().zip(fates) {
                match (plan.ours, &plan.line) {
                    (Some(command), Some(line)) => {
                        let remark = fate.as_ref().and_then(|fate| fate.remark()).map(|remark| format!(" ({remark})")).unwrap_or_default();
                        out.push_str(&format!("    key: {} -> {command} [{line}]{remark}\n", plan.found.key));
                    }
                    _ => out.push_str(&format!("    key-left: {} ({}): {}\n", plan.found.key, plan.found.does, plan.why.as_deref().unwrap_or_default())),
                }
            }
            for note in &read.notes {
                out.push_str(&format!("    note: {note}\n"));
            }
        }
        if self.can_add_keys() {
            out.push_str(&format!("  keys-add: can be done ({})\n", self.keys_to_add()));
        } else {
            out.push_str("  keys-add: not offered\n");
        }
        if self.can_ask_agent() {
            if self.keys.agents.is_empty() {
                out.push_str("  keys-agent: no agent is installed\n");
            } else {
                let titles: Vec<&str> = self.keys.agents.iter().map(|agent| agent.title.as_str()).collect();
                out.push_str(&format!("  keys-agent: {}\n", titles.join(", ")));
            }
            if self.keys.choosing {
                out.push_str("  keys-agent-choice: open\n");
            }
        }
        match &self.keys.outcome {
            Some(Outcome::Added { count, rows, config, backup, .. }) => {
                out.push_str(&format!("  keys-added: {count} keys, {rows} rows ({})\n", crate::install::shown(config)));
                if let Some(backup) = backup {
                    out.push_str(&format!("  keys-backup: {}\n", crate::install::shown(backup)));
                }
            }
            Some(Outcome::Nothing) => out.push_str("  keys-added: nothing to write\n"),
            Some(Outcome::Failed(problem)) => out.push_str(&format!("  keys-failed: {problem}\n")),
            None => {}
        }
        out
    }

    // ---- the pieces ----------------------------------------------------------

    /// One key that has a command: their key, an arrow, and Cursio's command with the key it would be, and under it what becomes of the key when
    /// it does not simply come along.
    fn key_row(&self, plan: &KeyPlan, remark: Option<String>, prefix: Option<&Chord>) -> Div {
        let theme = self.theme;
        // The command is called as the Keyboard page calls it (`Row::title`: in the language of the window, and as the system says it), not by the English words of the table.
        let command = plan.ours.and_then(row_of).map_or_else(|| plan.ours.unwrap_or_default().to_string(), |row| row.title().to_string());
        let glyphs = plan.line.as_deref().and_then(Token::parse).map(|token| token.glyphs_after(prefix)).unwrap_or_default();
        let kept = remark.is_some();
        let tone = if kept { theme.text_dim } else { theme.text };
        div()
            .flex_none()
            .py(px(3.0))
            .flex()
            .items_start()
            .gap(px(10.0))
            .child(key_cell(theme.text_dim, 12.5, plan.found.key.clone()))
            .child(div().flex_none().text_size(px(12.5)).text_color(theme.text_dim).child("\u{2192}"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_x(px(8.0))
                            .text_size(px(12.5))
                            .child(div().min_w_0().text_color(tone).child(SharedString::from(command)))
                            .child(div().min_w_0().text_color(theme.text_dim).child(SharedString::from(glyphs))),
                    )
                    .when_some(remark, |cell, remark| cell.child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(remark)))),
            )
    }

    /// One key that has no command: their key and what it does, and why it does not come.
    fn left_row(&self, plan: &KeyPlan) -> Div {
        let theme = self.theme;
        div()
            .flex_none()
            .py(px(3.0))
            .flex()
            .items_start()
            .gap(px(10.0))
            .child(key_cell(theme.text_dim, 12.0, plan.found.key.clone()))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(12.0)).text_color(theme.text_dim).child(SharedString::from(plan.found.does.clone())))
                    .child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(plan.why.clone().unwrap_or_default()))),
            )
    }

    /// The line that says how many keys there are to add and holds the one button.
    fn keys_action(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let loaded = self.keys.loaded.as_ref();
        let (can, to_add) = (self.can_add_keys(), self.keys_to_add());
        let left: usize = loaded.map_or(0, |loaded| loaded.blocks.iter().filter_map(|block| block.read.as_ref().ok()).map(KeyRead::left).sum());
        let words = if self.keys.reading {
            tr!("Reading\u{2026}").to_string()
        } else if matches!(self.keys.outcome, Some(Outcome::Added { .. })) {
            tr!("These keys are added").to_string()
        } else if to_add == 0 {
            tr!("There is no key to add: the ones that have a command of Cursio's are there already or are yours").to_string()
        } else {
            format!(
                "{}; {}",
                tr_n!(to_add, "{n} key can be added", "{n} keys can be added"),
                tr_n!(left, "{n} has no counterpart in Cursio", "{n} have no counterpart in Cursio")
            )
        };
        div()
            .flex_none()
            .py(px(6.0))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(12.0))
            .child(div().flex_1().min_w(px(180.0)).text_size(px(12.5)).text_color(theme.text).child(SharedString::from(words)))
            .when(can, |row| {
                row.child(named(
                    widgets::button("import-keys-add", tr!("Add these keys"), Kind::Primary, theme)
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.add_keys(cx))),
                    || "import-keys-add".to_string(),
                ))
            })
            .when(self.can_ask_agent(), |row| {
                let label = if self.keys.agents.is_empty() { tr!("No agent is installed") } else { tr!("Let my agent finish this") };
                row.child(named(
                    widgets::button("import-keys-agent", label, Kind::Secondary, theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_agent_choice(cx))),
                    || "import-keys-agent".to_string(),
                ))
            })
    }

    /// What the button that hands the rest to an agent opens: the choice of the agent, each with its mark, and the text that the agent is given, shown
    /// whole; or, where no agent is installed, why nothing starts and the button that goes to where agents are set up.
    fn agent_area(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let area = div().flex_none().flex().flex_col();
        if !self.keys.choosing || !self.can_ask_agent() {
            return area;
        }
        if self.keys.agents.is_empty() {
            return area.child(
                div()
                    .flex_none()
                    .py(px(6.0))
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(12.0))
                    .child(
                        div()
                            .flex_1()
                            .min_w(px(180.0))
                            .text_size(px(12.0))
                            .text_color(theme.text_dim)
                            .child(tr!("No agent that Cursio can start is installed, so there is no one to hand the rest to. Set up agents shows how to install one.")),
                    )
                    .child(named(
                        widgets::button("import-keys-setup", tr!("Set up agents"), Kind::Secondary, theme).on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ImportEvent::SetUpAgents))),
                        || "import-keys-setup".to_string(),
                    )),
            );
        }
        let brief = self.agent_brief().unwrap_or_default();
        let choices = self.keys.agents.iter().enumerate().map(|(ix, agent)| {
            let name = format!("import-keys-agent-{ix}");
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(crate::welcome_ui::agent_tile(theme, &agent.title, 22.0, None))
                .child(named(
                    widgets::button(SharedString::from(name.clone()), agent.title.clone(), Kind::Secondary, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.ask_agent(ix, cx))),
                    move || name.clone(),
                ))
        });
        area.child(self.section(tr!("Which agent should finish this?")))
            .child(self.note(
                tr!("It starts in a new pane at the right, as if you had opened it yourself, with the text below as its first message. It shows you the file before it saves, and you answer it there."),
                theme.text_dim,
            ))
            .child(div().flex_none().py(px(6.0)).flex().flex_wrap().gap(px(10.0)).children(choices))
            .child(named(
                div()
                    .id("import-keys-brief")
                    .flex_none()
                    .max_h(px(200.0))
                    .overflow_y_scroll()
                    .p(px(10.0))
                    .shaped(Form::Control)
                    // The brief has no fill of its own: it stands on the sheet, whose fill is what floats, so its edge is that fill's.
                    .edged(crate::design::edge_on(&theme, crate::design::fill(&theme, crate::design::Tone::Floating)))
                    .text_size(px(11.5))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(brief)),
                || "import-keys-brief".to_string(),
            ))
    }

    /// What the last click on the button did.
    fn keys_outcome(&self) -> Option<Div> {
        let theme = self.theme;
        let outcome = self.keys.outcome.as_ref()?;
        let mut column = div().flex_none().flex().flex_col();
        match outcome {
            Outcome::Added { count, rows, config, backup, prefix } => {
                column = column.child(self.section(tr!("Keys added"))).child(self.note(tr_n!(*count, "{n} key is added.", "{n} keys are added."), theme.text));
                if *rows > 0 {
                    column = column.child(self.note(
                        tr_n!(
                            *rows,
                            "{n} command got a row in [keys] of {config}.",
                            "{n} commands got a row in [keys] of {config}.",
                            config = crate::install::shown(config)
                        ),
                        theme.text,
                    ));
                }
                if let Some(prefix) = prefix {
                    let glyphs = Chord::parse(prefix).map_or_else(|| prefix.clone(), |chord| chord.glyphs());
                    column = column.child(self.note(tr_f!("The prefix is {glyphs}: a terminal pane gets that key only when it is pressed twice.", glyphs = glyphs), theme.text));
                }
                if let Some(backup) = backup {
                    column = column.child(self.note(tr_f!("The settings file as it was is kept in {}.", crate::install::shown(backup)), theme.text_dim));
                }
                column = column.child(self.note(tr!("Settings, Keyboard shows them, and takes any of them away."), theme.text_dim));
            }
            Outcome::Nothing => {
                column = column.child(self.section(tr!("Keys added"))).child(self.note(tr!("There was nothing to write."), theme.text_dim));
            }
            Outcome::Failed(problem) => {
                column = column.child(self.section(tr!("The keys were not added"))).child(self.note(problem.clone(), theme.danger));
            }
        }
        Some(column)
    }

    /// The keys part, from its heading to what the last click did.
    pub(super) fn keys_part(&self, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let mut column = div().flex_none().flex().flex_col();
        if self.keys.found.is_empty() {
            return column
                .child(self.section(tr!("Keys")))
                .child(self.note(tr!(crate::os_words::system_words(tr_const!("No keys of another terminal were found on this Mac (tmux, zellij, kitty, Herdr, WezTerm, Alacritty, Ghostty, iTerm2)."))), theme.text_dim));
        }
        let Some(loaded) = &self.keys.loaded else {
            return column.child(self.section(tr!("Keys"))).child(self.note(tr!("Reading the keys\u{2026}"), theme.text_dim));
        };
        let mut ok = 0;
        for (at, block) in loaded.blocks.iter().enumerate() {
            column = column
                .child(self.section(tr_f!("Keys found in your {} configuration", block.source.title())))
                .child(self.note(tail(&crate::install::shown(&block.path), 60), theme.text_dim));
            if at == 0 {
                column = column.child(self.keys_action(cx)).child(self.agent_area(cx));
            }
            let read = match &block.read {
                Ok(read) => read,
                Err(problem) => {
                    column = column.child(self.note(problem.clone(), theme.danger));
                    continue;
                }
            };
            let fates = &loaded.judged.fates[ok];
            ok += 1;
            if read.is_empty() {
                column = column.child(self.note(tr!("The file has no keys that Cursio can read."), theme.text_dim));
            }
            if let Some(prefix) = &read.prefix {
                column = column.child(self.prefix_row(prefix, loaded));
            }
            let mut listed = 0;
            for (plan, fate) in read.plans.iter().zip(fates) {
                if fate.is_none() {
                    continue;
                }
                if listed == MOST_LISTED {
                    column = column.child(self.note(tr_n!(read.mapped() - MOST_LISTED, "And {n} key more.", "And {n} keys more."), theme.text_dim));
                    break;
                }
                listed += 1;
                column = column.child(self.key_row(plan, fate.as_ref().and_then(|fate| fate.remark()), loaded.prefix.as_ref()));
            }
            if read.left() > 0 {
                column = column.child(self.section(tr!("No counterpart in Cursio")));
                for plan in read.plans.iter().filter(|plan| !plan.is_mapped()).take(MOST_LISTED) {
                    column = column.child(self.left_row(plan));
                }
                if read.left() > MOST_LISTED {
                    column = column.child(self.note(tr_n!(read.left() - MOST_LISTED, "And {n} key more.", "And {n} keys more."), theme.text_dim));
                }
            }
            for note in &read.notes {
                column = column.child(self.note(tr_f!("Note: {note}", note = note), theme.text_dim));
            }
        }
        column.when_some(self.keys_outcome(), |column, outcome| column.child(outcome))
    }

    /// The prefix of a file as a row: what it is there and what it comes to.
    fn prefix_row(&self, prefix: &crate::import::PrefixPlan, loaded: &Loaded) -> Div {
        let theme = self.theme;
        let (to, remark) = match &prefix.word {
            Some(word) => {
                let glyphs = Chord::parse(word).map_or_else(|| word.clone(), |chord| chord.glyphs());
                let remark = if loaded.judged.brought.prefix.as_deref() == Some(word.as_str()) {
                    Some(tr!("A terminal pane gets this key only when it is pressed twice").to_string())
                } else {
                    Some(tr!("Cursio has a prefix already, and the keys after it follow that one").to_string())
                };
                (tr_f!("Prefix {glyphs}", glyphs = glyphs), remark)
            }
            None => (tr!("Prefix").to_string(), prefix.why.clone()),
        };
        div()
            .flex_none()
            .py(px(3.0))
            .flex()
            .items_start()
            .gap(px(10.0))
            .child(key_cell(theme.text_dim, 12.5, prefix.found.key.clone()))
            .child(div().flex_none().text_size(px(12.5)).text_color(theme.text_dim).child("\u{2192}"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(to)))
                    .when_some(remark, |cell, remark| cell.child(div().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(remark)))),
            )
    }
}

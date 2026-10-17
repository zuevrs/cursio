//! What a manager sees of the agents it started, and the teams that can be started from it.
//!
//! An agent that the person marks as a manager is an ordinary agent pane: what it started are its panes (`parent_pane`, see
//! `wire::subtree_panes`), and this module is how a window and the server say what they did:
//! - The feed: `Ring` is what the server keeps in memory of the last `FEED_KEPT` things that happened to the panes of one pane,
//!   `Told`, `take_told`, `Count`, `lines` and `Feed` are what a window makes of it for the row of the manager in the Sessions panel and the
//!   strip over its chat, with what a pane did again and again folded into one line that counts it (`fold`).
//! - `TeamPreset` provides built-in multi-agent team templates (`Starter: Builder + Reviewer` and `Lead + 2 Workers`) and generates
//!   `RigConfig` / `rigs::Plan` launch plans with coordinated role prompts (`dev-build`, `dev-review`, `dev-lead`). Nothing starts from
//!   them: `cursio manager plan NAME` prints the seats, and what "Brief This Manager" says to a manager (`brief_words`) names them. The
//!   teams that a person writes down are the `[[rig]]` tables of the config (`rigs`), which a manager starts with `cursio rig up`.

use crate::config::{RigConfig, SeatConfig};
use crate::control::Args;
use crate::sessions::Product;
use crate::wire::{FeedEvent, FeedKind};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};

// ---- The feed -----------------------------------------------------------------------------------

/// How many lines the server keeps of what the panes that a pane started did, for each pane that started any. They are kept in
/// memory only: nothing of them is written down, and a server that is started again has none. More are kept than are shown
/// (`FEED_SHOWN`): a pane that goes round asking and finishing is two lines of the feed however many times it did, so the lines that
/// are shown are made of more things that happened than there are lines.
pub const FEED_KEPT: usize = 200;

/// How many lines of a feed a person is shown, once the runs of one thing that a pane did again and again are folded (`fold`).
pub const FEED_SHOWN: usize = 50;

/// How many characters of what a pane asked, or why it failed, go into a line.
const FEED_SAID: usize = 160;

/// One line of a ring, as the server keeps it.
#[derive(Clone, Debug)]
struct Entry {
    n: u64,
    at: Instant,
    pane: u32,
    name: String,
    kind: FeedKind,
    took: Option<Duration>,
    said: Option<String>,
}

impl Entry {
    /// The line as it is told: how long ago it was by the clock the caller has now.
    fn event(&self, now: Instant) -> FeedEvent {
        FeedEvent {
            n: self.n,
            pane: self.pane,
            name: self.name.clone(),
            kind: self.kind,
            ago: now.saturating_duration_since(self.at).as_secs(),
            took: self.took.map(|took| took.as_secs()),
            said: self.said.clone(),
        }
    }
}

/// What the server remembers of the panes that one pane started: the last `FEED_KEPT` things that happened to them, and what each of
/// them did last, so that the same thing twice is told once. It does not read a clock: the moments are the caller's (`at`, `now`).
#[derive(Debug, Default)]
pub struct Ring {
    /// Oldest first.
    kept: VecDeque<Entry>,
    /// What each pane did last, as far as it was told. A pane that is at work has nothing standing.
    standing: HashMap<u32, FeedKind>,
    /// How many lines were ever kept: the number of the newest.
    count: u64,
}

impl Ring {
    /// A pane is at work. There is nothing to tell of that, but it is no longer what it last was, so that its next question, failure or
    /// finish is news again.
    pub fn working(&mut self, pane: u32) {
        self.standing.remove(&pane);
    }

    /// Keeps what happened to a pane, and says it as a line; none when the pane was in that state already (it asked twice in a row, or
    /// two ways of ending were seen). What it asked or why it failed is redacted and cut to one line.
    pub fn note(&mut self, at: Instant, pane: u32, name: &str, kind: FeedKind, took: Option<Duration>, said: Option<&str>) -> Option<FeedEvent> {
        if self.standing.get(&pane) == Some(&kind) {
            return None;
        }
        self.count += 1;
        let entry = Entry {
            n: self.count,
            at,
            pane,
            name: name.trim().to_string(),
            kind,
            took,
            said: said.map(one_line_of).filter(|said| !said.is_empty()),
        };
        let told = entry.event(at);
        self.kept.push_back(entry);
        while self.kept.len() > FEED_KEPT {
            self.kept.pop_front();
        }
        self.standing.insert(pane, kind);
        // The ring forgets panes as it forgets their lines: what stands for a pane that has none left is of no use.
        if self.standing.len() > 2 * FEED_KEPT {
            let kept = &self.kept;
            self.standing.retain(|pane, _| kept.iter().any(|entry| entry.pane == *pane));
        }
        Some(told)
    }

    /// A pane that is not one of the panes this ring is about any more (the person put it under another manager): its lines go, and what
    /// stood for it, so that what it says if it ever comes back is news. What the feed said of it was true then, but it would stand here
    /// as the last word on a pane that is somebody else's now (a "waiting for you" that nobody in this feed can answer).
    pub fn forget(&mut self, pane: u32) {
        self.kept.retain(|entry| entry.pane != pane);
        self.standing.remove(&pane);
    }

    /// What is kept, newest first, with how long ago each line was at `now`.
    pub fn events(&self, now: Instant) -> Vec<FeedEvent> {
        self.kept.iter().rev().map(|entry| entry.event(now)).collect()
    }
}

/// What a pane said, in one line: the first with something in it, with the secrets taken out, cut to `FEED_SAID` characters.
fn one_line_of(said: &str) -> String {
    let redacted = crate::report::redact(said.trim());
    let line = redacted.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    if line.chars().count() <= FEED_SAID {
        return line.to_string();
    }
    let mut cut: String = line.chars().take(FEED_SAID - 1).collect();
    cut.push('\u{2026}');
    cut
}

/// A span of time in the short words of a line of the feed: `40s`, `4m`, `2h`, `3d`.
fn span_words(secs: u64) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m", secs / 60),
        3600..=86_399 => format!("{}h", secs / 3600),
        _ => format!("{}d", secs / 86_400),
    }
}

/// How long ago a line was: `now` for the first few seconds, then the span.
pub fn ago_words(secs: u64) -> String {
    if secs < 5 { "now".to_string() } else { span_words(secs) }
}

/// What a line says happened, in the words of the feed: `started`, `finished in 4m`, `waiting for you`, `failed`, `ended`.
pub fn line_words(kind: FeedKind, took: Option<u64>) -> String {
    match (kind, took) {
        (FeedKind::Started, _) => "started".to_string(),
        (FeedKind::Finished, Some(secs)) if secs > 0 => format!("finished in {}", span_words(secs)),
        (FeedKind::Finished, _) => "finished".to_string(),
        (FeedKind::Waiting, _) => "waiting for you".to_string(),
        (FeedKind::Failed, _) => "failed".to_string(),
        (FeedKind::Ended, _) => "ended".to_string(),
    }
}

/// A line of a feed as a window keeps it: what the server told, and the moment it happened by this computer's clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub event: FeedEvent,
    pub at: Instant,
}

/// Takes lines that the server told into what a window keeps of one feed: a line that is there already (told as news, and again in the
/// ring that was asked for) stays as it was, the newest is first, and no more than `FEED_KEPT` are kept.
pub fn take_told(kept: &mut Vec<Told>, arrived: Vec<FeedEvent>, now: Instant) {
    for event in arrived {
        if kept.iter().any(|told| told.event.n == event.n) {
            continue;
        }
        let at = now.checked_sub(Duration::from_secs(event.ago)).unwrap_or(now);
        kept.push(Told { event, at });
    }
    kept.sort_by_key(|told| std::cmp::Reverse(told.event.n));
    kept.truncate(FEED_KEPT);
}

/// How the panes that a manager started stand now (from the family, not from the ring): the numbers that the line over the feed says.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub working: usize,
    /// Waiting for the person.
    pub asking: usize,
    pub failed: usize,
    pub done: usize,
}

impl Count {
    /// How many panes are counted.
    pub fn panes(self) -> usize {
        self.working + self.asking + self.failed + self.done
    }

    /// `2 working, 1 needs you`: what works first, then what wants the person, what failed, and what is done.
    pub fn words(self) -> String {
        let mut parts: Vec<String> = Vec::new();
        if self.working > 0 {
            parts.push(format!("{} working", self.working));
        }
        match self.asking {
            0 => {}
            1 => parts.push("1 needs you".to_string()),
            many => parts.push(format!("{many} need you")),
        }
        if self.failed > 0 {
            parts.push(format!("{} failed", self.failed));
        }
        if self.done > 0 {
            parts.push(format!("{} done", self.done));
        }
        if parts.is_empty() { "nothing running".to_string() } else { parts.join(", ") }
    }
}

/// A line of the feed as it is shown: who, what happened, how many times, how long ago.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub n: u64,
    pub pane: u32,
    /// What the pane is called now when the window has it, else what it was called then, else its number.
    pub name: String,
    pub kind: FeedKind,
    /// What happened: `finished in 4m`.
    pub words: String,
    /// How long ago: `now`, `40s`, `4m`.
    pub ago: String,
    /// What the pane asked or why it failed, for the line's tooltip.
    pub said: Option<String>,
    /// Whether the window has the pane, so that the line can open it.
    pub there: bool,
    /// How many times the pane did it, in a run that was folded into this line (`fold`): one for a line that stands alone. What the line
    /// says (`n`, `words`, `ago`, `said`) is what the newest of them said.
    pub times: usize,
}

impl Line {
    /// The line as one row of words for a script (`describe`): the name, what happened, how many times when it was more than once, how
    /// long ago, `gone` when the window has not the pane any more, and what the pane said when there is something.
    pub fn describe(&self) -> String {
        let said = self.said.as_ref().map(|said| format!(" | said: {said}")).unwrap_or_default();
        let times = times_words(self.times).map(|times| format!(" | {times}")).unwrap_or_default();
        format!("{} | {}{times} | {}{}{said}", self.name, self.words, self.ago, if self.there { "" } else { " | gone" })
    }
}

/// How a line says that the pane did it more than once: the multiplication sign (U+00D7) and the count; nothing for a line of one.
pub fn times_words(times: usize) -> Option<String> {
    (times > 1).then(|| format!("\u{d7}{times}"))
}

/// The lines of a feed, newest first, as they are shown at `now`: what a pane did again and again is one line (`fold`), and no more than
/// `FEED_SHOWN` lines. `name_of` is what the window calls a pane that it has; `is_there` says whether it has it.
pub fn lines(told: &[Told], now: Instant, name_of: impl Fn(u32) -> Option<String>, is_there: impl Fn(u32) -> bool) -> Vec<Line> {
    let each = told
        .iter()
        .map(|told| {
            let event = &told.event;
            let name = name_of(event.pane)
                .filter(|name| !name.trim().is_empty())
                .or_else(|| Some(event.name.clone()).filter(|name| !name.is_empty()))
                .unwrap_or_else(|| format!("agent {}", event.pane));
            Line {
                n: event.n,
                pane: event.pane,
                name,
                kind: event.kind,
                words: line_words(event.kind, event.took),
                ago: ago_words(now.saturating_duration_since(told.at).as_secs()),
                said: event.said.clone(),
                there: is_there(event.pane),
                times: 1,
            }
        })
        .collect();
    let mut shown = fold(each);
    shown.truncate(FEED_SHOWN);
    shown
}

/// Folds the lines of a feed, newest first, so that what a pane did again and again is one line that counts it. Of the lines of one pane
/// that follow each other, those that say the same kind of thing are one: it stands where the newest of them stood, says what that one
/// said and how long ago, and counts them all. A pane that goes round (asks, finishes, asks, finishes) is two lines however many rounds
/// it went; a line of another pane between two lines of one keeps them apart, so that the feed is still what happened in the order it did.
pub fn fold(lines: Vec<Line>) -> Vec<Line> {
    let mut folded: Vec<Line> = Vec::new();
    // Where in `folded` the lines of the run of the pane that is being read stand.
    let mut run: Vec<usize> = Vec::new();
    for line in lines {
        if folded.last().is_none_or(|last| last.pane != line.pane) {
            run.clear();
        }
        match run.iter().copied().find(|&at| folded[at].kind == line.kind) {
            Some(at) => folded[at].times += line.times,
            None => {
                run.push(folded.len());
                folded.push(line);
            }
        }
    }
    folded
}

/// What the lines of a feed say in a run that takes pictures to keep (`widgets::deterministic_clock`): each is `now`, the word of the
/// newest bucket, and a pane that finished took no time, so that two pictures of one scene read the same. What the clock of the
/// machine would change from one picture to the next is how long ago each line was and how long a quick pane took (`finished in 1s`).
#[cfg(feature = "offscreen")]
pub fn steady(lines: Vec<Line>) -> Vec<Line> {
    lines.into_iter().map(|line| Line { ago: ago_words(0), words: line_words(line.kind, None), ..line }).collect()
}

/// What the window tells a manager's two views of its feed (the Sessions row, the strip over its chat): how its panes stand, and what
/// they did lately.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Feed {
    pub count: Count,
    pub lines: Vec<Line>,
}

impl Feed {
    /// Whether there is nothing to show: no pane under the manager, and nothing that any did.
    pub fn is_empty(&self) -> bool {
        self.count.panes() == 0 && self.lines.is_empty()
    }

    /// How a view of the feed says itself to a script (`describe`): the words over it, a row for each of the first `shown` lines, and how
    /// many more there are. `label` is the view's own (`sessions feed pane 1`, `chat feed`). Nothing when there is nothing to show.
    pub fn describe(&self, label: &str, shown: usize) -> Vec<String> {
        if self.is_empty() {
            return Vec::new();
        }
        let mut out = vec![format!("{label}: {}", self.count.words())];
        out.extend(self.lines.iter().take(shown).map(|line| format!("{label} line: {}", line.describe())));
        let more = self.lines.len().saturating_sub(shown);
        if more > 0 {
            out.push(format!("{label} more: {more}"));
        }
        out
    }
}

// ---- Team Rig Presets ---------------------------------------------------------------------------

/// Role prompt identifier for an implementation / builder seat.
pub const ROLE_DEV_BUILD: &str = "dev-build";
/// Role prompt identifier for an adversarial code reviewer seat.
pub const ROLE_DEV_REVIEW: &str = "dev-review";
/// Role prompt identifier for a coordinator / lead seat.
pub const ROLE_DEV_LEAD: &str = "dev-lead";

/// Built-in multi-agent team template kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PresetKind {
    /// 2 seats: implementation (`builder` in an isolated worktree) + adversarial code review (`reviewer`).
    BuilderReviewer,
    /// 3 seats: coordinator (`lead`) + 2 parallel builders (`worker-1`, `worker-2`) in isolated worktrees.
    LeadTwoWorkers,
}

impl PresetKind {
    pub const ALL: [PresetKind; 2] = [PresetKind::BuilderReviewer, PresetKind::LeadTwoWorkers];

    pub fn slug(self) -> &'static str {
        match self {
            PresetKind::BuilderReviewer => "builder-reviewer",
            PresetKind::LeadTwoWorkers => "lead-2-workers",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            PresetKind::BuilderReviewer => "Starter: Builder + Reviewer",
            PresetKind::LeadTwoWorkers => "Lead + 2 Workers",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            PresetKind::BuilderReviewer => {
                "2 seats: implementation in an isolated worktree + adversarial code review."
            }
            PresetKind::LeadTwoWorkers => {
                "3 seats: coordinator + 2 parallel builders in isolated worktrees."
            }
        }
    }

    pub fn from_name(name: &str) -> Option<PresetKind> {
        let norm = name.trim().to_ascii_lowercase();
        match norm.as_str() {
            "builder-reviewer"
            | "builder_reviewer"
            | "starter"
            | "starter: builder + reviewer"
            | "builder+reviewer" => Some(PresetKind::BuilderReviewer),
            "lead-2-workers"
            | "lead_2_workers"
            | "lead-workers"
            | "lead + 2 workers"
            | "lead+2workers"
            | "lead" => Some(PresetKind::LeadTwoWorkers),
            _ => None,
        }
    }
}

/// Template for one seat in a `TeamPreset`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PresetSeat {
    pub name: String,
    pub role_id: String,
    pub worktree: bool,
}

/// Built-in multi-agent team preset that generates a `RigConfig` and `rigs::Plan` launch plan
/// with coordinated role prompts (`dev-build`, `dev-review`, `dev-lead`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TeamPreset {
    pub kind: PresetKind,
    pub id: String,
    pub title: String,
    pub description: String,
    pub seats: Vec<PresetSeat>,
}

impl TeamPreset {
    /// Returns all built-in team rig presets.
    pub fn all() -> Vec<TeamPreset> {
        PresetKind::ALL.into_iter().map(TeamPreset::of).collect()
    }

    /// Looks up a built-in preset by slug or title (`"builder-reviewer"`, `"Starter: Builder + Reviewer"`,
    /// `"lead-2-workers"`, `"Lead + 2 Workers"`).
    pub fn by_name(name: &str) -> Option<TeamPreset> {
        PresetKind::from_name(name).map(TeamPreset::of)
    }

    /// Constructs the `TeamPreset` definition for `kind`.
    pub fn of(kind: PresetKind) -> Self {
        let seats = match kind {
            PresetKind::BuilderReviewer => vec![
                PresetSeat {
                    name: "builder".to_string(),
                    role_id: ROLE_DEV_BUILD.to_string(),
                    worktree: true,
                },
                PresetSeat {
                    name: "reviewer".to_string(),
                    role_id: ROLE_DEV_REVIEW.to_string(),
                    worktree: false,
                },
            ],
            PresetKind::LeadTwoWorkers => vec![
                PresetSeat {
                    name: "lead".to_string(),
                    role_id: ROLE_DEV_LEAD.to_string(),
                    worktree: false,
                },
                PresetSeat {
                    name: "worker-1".to_string(),
                    role_id: ROLE_DEV_BUILD.to_string(),
                    worktree: true,
                },
                PresetSeat {
                    name: "worker-2".to_string(),
                    role_id: ROLE_DEV_BUILD.to_string(),
                    worktree: true,
                },
            ],
        };
        TeamPreset {
            kind,
            id: kind.slug().to_string(),
            title: kind.title().to_string(),
            description: kind.description().to_string(),
            seats,
        }
    }

    /// Generates a `RigConfig` using `product` for every seat in the team and `project_dir` as the root folder.
    pub fn to_rig_config(&self, rig_name: &str, product: Product, project_dir: &str) -> RigConfig {
        self.to_rig_config_with_products(rig_name, &BTreeMap::new(), product, project_dir)
    }

    /// Generates a `RigConfig` allowing per-seat `Product` overrides (falling back to `default_product`).
    pub fn to_rig_config_with_products(
        &self,
        rig_name: &str,
        seat_products: &BTreeMap<String, Product>,
        default_product: Product,
        project_dir: &str,
    ) -> RigConfig {
        let clean_rig = if rig_name.trim().is_empty() {
            self.id.clone()
        } else {
            rig_name.trim().to_string()
        };
        let peer_names: Vec<String> = self.seats.iter().map(|s| format!("{clean_rig}/{}", s.name)).collect();
        let seats = self
            .seats
            .iter()
            .map(|seat| {
                let prod = seat_products.get(&seat.name).copied().unwrap_or(default_product);
                let run = Some(agent_command_for_product(prod).to_string());
                let prompt = Some(role_prompt(
                    &seat.role_id,
                    &clean_rig,
                    &seat.name,
                    &peer_names,
                    prod,
                    project_dir,
                ));
                SeatConfig {
                    name: seat.name.clone(),
                    run,
                    prompt,
                    cwd: None,
                    worktree: seat.worktree,
                    machine: None,
                }
            })
            .collect();

        RigConfig {
            name: clean_rig,
            cwd: Some(project_dir.to_string()),
            machine: None,
            seats,
        }
    }

    /// Generates both the `RigConfig` and the `rigs::Plan` launch steps for this team preset.
    pub fn launch_plan(&self, rig_name: &str, product: Product, project_dir: &str) -> (RigConfig, Vec<crate::rigs::Plan>) {
        let rig = self.to_rig_config(rig_name, product, project_dir);
        let plans = crate::rigs::plan(&rig, Some(project_dir), Some(Path::new(project_dir)));
        (rig, plans)
    }
}

/// Builds the coordinated system/initial role prompt (`dev-build`, `dev-review`, `dev-lead`)
/// customized for the chosen agent `Product`, rig/seat topology, and project directory.
pub fn role_prompt(
    role_id: &str,
    rig_name: &str,
    seat_name: &str,
    peer_panes: &[String],
    product: Product,
    project_dir: &str,
) -> String {
    let agent_name = product.name();
    let peers = peer_panes.join(", ");
    match role_id {
        ROLE_DEV_BUILD => format!(
            "[{ROLE_DEV_BUILD}] You are `{rig_name}/{seat_name}` ({agent_name}) working on `{project_dir}` \
             in your own isolated git worktree (team panes: {peers}). Implement the assigned task with focused, \
             well-tested commits, run verification checks before finishing, and report your branch and diff \
             for review."
        ),
        ROLE_DEV_REVIEW => format!(
            "[{ROLE_DEV_REVIEW}] You are `{rig_name}/{seat_name}` ({agent_name}) reviewing changes in `{project_dir}` \
             (team panes: {peers}). Perform an adversarial two-axis review (Spec compliance and Code quality/regressions) \
             on the builder worktree branch, run tests to verify edge cases, and report concrete findings."
        ),
        ROLE_DEV_LEAD => format!(
            "[{ROLE_DEV_LEAD}] You are `{rig_name}/{seat_name}` ({agent_name}) coordinating the team in `{project_dir}` \
             (team panes: {peers}). Decompose the objective into independent vertical tasks for the parallel worker \
             seats (`{rig_name}/worker-1`, `{rig_name}/worker-2`), monitor their status and pending asks, and \
             verify and integrate their worktree branches."
        ),
        other => format!(
            "[{other}] You are `{rig_name}/{seat_name}` ({agent_name}) in `{project_dir}` (team panes: {peers})."
        ),
    }
}

/// What a manager is told when the person asks for it ("Brief This Manager"): where to read how an agent starts, waits for and hears from
/// other agents, which teams there are, and that it starts an agent only when it is asked to. One line, so that any program takes it as
/// one piece, and it does not end with Enter: the person reads it first.
pub fn brief_words() -> String {
    let teams: Vec<&str> = PresetKind::ALL.iter().map(|kind| kind.slug()).collect();
    format!(
        "You lead the agents you start from this pane. Read how with `cursio --skill`. Teams to start from: {} \
         (`cursio manager plan NAME` shows the seats). Start an agent only when I ask you to.",
        teams.join(", ")
    )
}

fn agent_command_for_product(product: Product) -> &'static str {
    match product {
        Product::Claude => "claude",
        Product::Codex => "codex",
        Product::Cursor => "cursor-agent",
        Product::Omp => "omp",
        Product::Pi => "pi",
        Product::OpenCode => "opencode",
    }
}

// ---- CLI (`cursio manager`) ---------------------------------------------------------------------

const USAGE: &str = "\
usage: cursio manager [presets|plan] [--json]
       cursio manager presets [--json]
       cursio manager plan <PRESET> [--name NAME] [--agent AGENT] [--cwd DIR] [--json]
";

pub fn command(args: &[String]) -> i32 {
    match run_cli(args) {
        Ok(text) => {
            print!("{text}");
            0
        }
        Err(message) => {
            eprintln!("cursio: {message}");
            2
        }
    }
}

pub fn run_cli(args: &[String]) -> Result<String, String> {
    if args.iter().any(|arg| matches!(arg.as_str(), "--help" | "-h" | "help")) {
        return Ok(USAGE.to_string());
    }
    let parsed = Args::read(args, &["--json"], &["--name", "--agent", "--cwd"])?;
    let json = parsed.flag(&["--json"]);
    let sub = parsed.words.first().map(String::as_str).unwrap_or("presets");

    match sub {
        "presets" => {
            let presets = TeamPreset::all();
            if json {
                return serde_json::to_string_pretty(&presets)
                    .map(|s| format!("{s}\n"))
                    .map_err(|e| e.to_string());
            }
            let mut out = String::new();
            for p in presets {
                let seats: Vec<String> = p
                    .seats
                    .iter()
                    .map(|s| format!("{}({})", s.name, s.role_id))
                    .collect();
                out.push_str(&format!("{:<18} {:<28} [{}]\n", p.id, p.title, seats.join(", ")));
            }
            Ok(out)
        }
        "plan" => {
            let Some(preset_word) = parsed.words.get(1) else {
                return Err(format!("`cursio manager plan` needs a preset name\n\n{USAGE}"));
            };
            let preset = TeamPreset::by_name(preset_word).ok_or_else(|| {
                format!("unknown team preset `{preset_word}` (expected builder-reviewer or lead-2-workers)")
            })?;
            let rig_name = parsed.option(&["--name"]).unwrap_or(&preset.id);
            let product = match parsed.option(&["--agent"]) {
                Some(word) => crate::accounts::product_named(word)
                    .ok_or_else(|| format!("unknown agent `{word}`"))?,
                None => Product::Claude,
            };
            let cwd = parsed
                .option(&["--cwd"])
                .map(str::to_string)
                .or_else(|| std::env::current_dir().ok().map(|p| p.display().to_string()))
                .unwrap_or_else(|| ".".to_string());
            let (rig, plans) = preset.launch_plan(rig_name, product, &cwd);
            if json {
                let payload = serde_json::json!({
                    "preset": preset.id,
                    "title": preset.title,
                    "rig": rig.name,
                    "cwd": rig.cwd,
                    "seats": rig.seats.iter().zip(plans.iter()).map(|(seat, plan)| serde_json::json!({
                        "name": seat.name,
                        "pane_name": plan.name,
                        "run": seat.run,
                        "prompt": seat.prompt,
                        "worktree": seat.worktree,
                        "cwd": plan.cwd,
                    })).collect::<Vec<_>>(),
                });
                return serde_json::to_string_pretty(&payload)
                    .map(|s| format!("{s}\n"))
                    .map_err(|e| e.to_string());
            }
            let mut out = format!("{} ({})\n", preset.title, rig.name);
            for (seat, plan) in rig.seats.iter().zip(plans.iter()) {
                out.push_str(&format!(
                    "  {} -> {} (worktree: {})\n",
                    plan.name,
                    seat.run.as_deref().unwrap_or("shell"),
                    seat.worktree
                ));
            }
            Ok(out)
        }
        other => Err(format!("unknown manager subcommand `{other}`\n\n{USAGE}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_brief_points_at_the_skill_names_the_presets_and_is_one_line_that_is_not_sent() {
        let words = brief_words();
        assert!(words.contains("`cursio --skill`"), "{words}");
        for kind in PresetKind::ALL {
            assert!(words.contains(kind.slug()), "{words} names {}", kind.slug());
        }
        // One piece for any program, which asks for the person's Enter, and says that nothing starts by itself.
        assert!(!words.contains('\n') && !words.ends_with('\n'), "{words}");
        assert!(words.contains("only when I ask you to"), "{words}");
        assert!(words.chars().count() < 400, "short enough to read before sending: {}", words.chars().count());
    }

    #[test]
    fn every_team_that_the_brief_names_is_one_that_the_command_lists_and_can_plan_and_the_other_way() {
        let words = |list: &[&str]| list.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        let brief = brief_words();
        let listed = run_cli(&words(&["presets"])).expect("presets");
        for kind in PresetKind::ALL {
            let slug = kind.slug();
            assert!(brief.contains(slug), "the brief names {slug}: {brief}");
            assert!(listed.contains(slug), "the command lists {slug}: {listed}");
            let plan = run_cli(&words(&["plan", slug, "--name", "t", "--cwd", "/tmp/proj"])).unwrap_or_else(|said| panic!("plan {slug}: {said}"));
            assert!(plan.contains("t/"), "a plan names its seats: {plan}");
        }
        // And the other way: no team is on offer that the brief leaves out.
        for preset in TeamPreset::all() {
            assert!(brief.contains(preset.kind.slug()), "the brief leaves out {}: {brief}", preset.kind.slug());
        }
    }

    /// The clock of a test: `secs` after the moment the test began.
    fn at(base: Instant, secs: u64) -> Instant {
        base + Duration::from_secs(secs)
    }

    #[test]
    fn a_ring_keeps_the_last_two_hundred_lines_newest_first_and_counts_how_long_ago_by_the_clock_it_is_given() {
        let base = Instant::now();
        let mut ring = Ring::default();
        // Each line is of a pane of its own, so that none is the same word twice.
        for step in 0..260u64 {
            ring.note(at(base, step), step as u32, "", FeedKind::Started, None, None).expect("news");
        }
        let events = ring.events(at(base, 300));
        assert_eq!(events.len(), FEED_KEPT);
        assert_eq!(events[0].pane, 259, "newest first");
        assert_eq!(events[0].ago, 41);
        assert_eq!(events.last().map(|event| (event.pane, event.ago)), Some((60, 240)), "the sixty oldest are gone");
        assert!(events.windows(2).all(|pair| pair[0].n > pair[1].n));
        // The ring reads no clock: the age moves when the caller says so, and a clock that is behind says none.
        assert_eq!(ring.events(at(base, 259))[0].ago, 0);
        assert_eq!(ring.events(base)[0].ago, 0);
    }

    #[test]
    fn the_same_word_twice_is_told_once_and_a_pane_that_worked_in_between_is_news_again() {
        let base = Instant::now();
        let mut ring = Ring::default();
        let note = |ring: &mut Ring, secs: u64, kind: FeedKind, took: Option<u64>| {
            ring.note(at(base, secs), 7, "builder", kind, took.map(Duration::from_secs), None)
        };
        assert!(note(&mut ring, 0, FeedKind::Started, None).is_some());
        ring.working(7);
        assert!(note(&mut ring, 10, FeedKind::Waiting, None).is_some());
        assert!(note(&mut ring, 11, FeedKind::Waiting, None).is_none(), "asked twice in a row");
        ring.working(7);
        let finished = note(&mut ring, 250, FeedKind::Finished, Some(252)).expect("finished");
        assert_eq!((finished.kind, finished.took), (FeedKind::Finished, Some(252)));
        assert!(note(&mut ring, 251, FeedKind::Finished, None).is_none());
        ring.working(7);
        assert!(note(&mut ring, 400, FeedKind::Finished, Some(20)).is_some(), "a second turn that ends is a second line");
        // Two ways of ending, the program and then the pane, are one line.
        assert!(note(&mut ring, 500, FeedKind::Ended, None).is_some());
        assert!(note(&mut ring, 501, FeedKind::Ended, None).is_none());
        let kinds: Vec<FeedKind> = ring.events(at(base, 501)).iter().map(|event| event.kind).collect();
        assert_eq!(kinds, [FeedKind::Ended, FeedKind::Finished, FeedKind::Finished, FeedKind::Waiting, FeedKind::Started]);
        assert_eq!(ring.events(at(base, 501))[0].name, "builder");
    }

    #[test]
    fn a_pane_that_goes_to_another_manager_leaves_no_word_in_the_ring_and_is_news_if_it_comes_back() {
        let base = Instant::now();
        let mut ring = Ring::default();
        ring.note(at(base, 0), 7, "builder", FeedKind::Started, None, None).expect("started");
        ring.note(at(base, 1), 8, "reviewer", FeedKind::Started, None, None).expect("started");
        ring.note(at(base, 10), 7, "builder", FeedKind::Waiting, None, Some("Run the tests?")).expect("asked");
        ring.forget(7);
        // Nothing of the pane stays, and what is of the others does, in its order.
        let left = ring.events(at(base, 20));
        assert_eq!(left.iter().map(|event| (event.pane, event.kind)).collect::<Vec<_>>(), [(8, FeedKind::Started)]);
        // It went on waiting over there; when it is back it asks the same thing, and that is a line, not "the same word twice".
        assert!(ring.note(at(base, 30), 7, "builder", FeedKind::Waiting, None, Some("Run the tests?")).is_some());
        // A pane that was never in it is no matter, and the numbers go on.
        ring.forget(99);
        assert_eq!(ring.events(at(base, 31)).iter().map(|event| event.n).collect::<Vec<_>>(), [4, 2]);
    }

    #[test]
    fn a_ring_does_not_remember_every_pane_there_ever_was() {
        let base = Instant::now();
        let mut ring = Ring::default();
        for pane in 0..500u32 {
            ring.note(at(base, u64::from(pane)), pane, "", FeedKind::Ended, None, None);
            assert!(ring.standing.len() <= 2 * FEED_KEPT, "{} panes stand after {pane}", ring.standing.len());
        }
        // A pane that is long forgotten is news when it speaks again, which is what a number that a window gave once more is.
        assert!(ring.note(at(base, 1000), 0, "", FeedKind::Ended, None, None).is_some());
        // One that is still in the ring is not.
        assert!(ring.note(at(base, 1001), 499, "", FeedKind::Ended, None, None).is_none());
    }

    #[test]
    fn what_a_pane_asked_is_one_line_with_the_secrets_taken_out_and_cut_short() {
        let base = Instant::now();
        let mut ring = Ring::default();
        let asked = "\n  Fetch https://me:hunter2@example.test/x now?\nsecond line";
        let said = ring.note(at(base, 0), 3, "", FeedKind::Waiting, None, Some(asked)).and_then(|event| event.said).expect("it said something");
        assert!(!said.contains("hunter2") && said.contains("Fetch https://me:"), "{said}");
        assert!(!said.contains('\n') && !said.contains("second line"), "{said}");
        let long = ring.note(at(base, 1), 4, "", FeedKind::Failed, None, Some(&"x".repeat(500))).and_then(|event| event.said).expect("long");
        assert_eq!(long.chars().count(), FEED_SAID);
        assert!(long.ends_with('\u{2026}'));
        // Nothing but white space is nothing said.
        assert_eq!(ring.note(at(base, 2), 5, "", FeedKind::Failed, None, Some("   \n ")).expect("failed").said, None);
    }

    #[test]
    fn a_line_says_what_happened_in_the_words_of_the_feed_and_how_long_ago() {
        assert_eq!(line_words(FeedKind::Started, None), "started");
        assert_eq!(line_words(FeedKind::Finished, Some(252)), "finished in 4m");
        assert_eq!(line_words(FeedKind::Finished, Some(45)), "finished in 45s");
        assert_eq!(line_words(FeedKind::Finished, Some(7200)), "finished in 2h");
        assert_eq!(line_words(FeedKind::Finished, Some(0)), "finished");
        assert_eq!(line_words(FeedKind::Finished, None), "finished");
        assert_eq!(line_words(FeedKind::Waiting, None), "waiting for you");
        assert_eq!(line_words(FeedKind::Failed, Some(30)), "failed");
        assert_eq!(line_words(FeedKind::Ended, None), "ended");
        assert_eq!([0, 4, 5, 59, 60, 3599, 3600, 86_400].map(ago_words), ["now", "now", "5s", "59s", "1m", "59m", "1h", "1d"]);
    }

    #[test]
    fn the_count_says_what_works_what_needs_the_person_what_failed_and_what_is_done() {
        let count = |working, asking, failed, done| Count { working, asking, failed, done }.words();
        assert_eq!(count(2, 1, 0, 0), "2 working, 1 needs you");
        assert_eq!(count(1, 2, 0, 0), "1 working, 2 need you");
        assert_eq!(count(0, 0, 1, 0), "1 failed");
        assert_eq!(count(3, 1, 2, 4), "3 working, 1 needs you, 2 failed, 4 done");
        assert_eq!(count(0, 0, 0, 3), "3 done");
        assert_eq!(count(0, 0, 0, 0), "nothing running");
        assert_eq!(Count { working: 2, asking: 1, failed: 0, done: 1 }.panes(), 4);
        assert!(Feed::default().is_empty());
        assert!(!Feed { count: Count { done: 1, ..Count::default() }, lines: Vec::new() }.is_empty());
    }

    #[test]
    fn the_lines_of_a_feed_are_named_by_the_window_when_it_has_the_pane_and_by_the_line_when_it_has_not() {
        let base = Instant::now();
        let event = |n: u64, pane: u32, name: &str, kind: FeedKind, ago: u64, took: Option<u64>| FeedEvent {
            n,
            pane,
            name: name.to_string(),
            kind,
            ago,
            took,
            said: (kind == FeedKind::Waiting).then(|| "Run the tests?".to_string()),
        };
        let mut told = Vec::new();
        // Told as they happened, the ring asked for after, and the oldest of it twice: each line is kept once, newest first.
        take_told(&mut told, vec![event(3, 9, "", FeedKind::Waiting, 0, None)], at(base, 1000));
        take_told(
            &mut told,
            vec![event(3, 9, "", FeedKind::Waiting, 30, None), event(2, 9, "builder", FeedKind::Finished, 330, Some(252)), event(1, 4, "", FeedKind::Ended, 900, None)],
            at(base, 1030),
        );
        assert_eq!(told.iter().map(|told| told.event.n).collect::<Vec<_>>(), [3, 2, 1]);
        let shown = lines(&told, at(base, 1060), |pane| (pane == 9).then(|| "reviewer".to_string()), |pane| pane == 9);
        assert_eq!(shown.len(), 3);
        // The first was told as news at 1000; the second telling of it did not move it.
        assert_eq!((shown[0].name.as_str(), shown[0].words.as_str(), shown[0].ago.as_str()), ("reviewer", "waiting for you", "1m"));
        assert_eq!(shown[0].said.as_deref(), Some("Run the tests?"));
        assert!(shown[0].there);
        assert_eq!((shown[1].name.as_str(), shown[1].words.as_str(), shown[1].ago.as_str()), ("reviewer", "finished in 4m", "6m"));
        // A pane that the window has not (it was closed) is called what the line says, or by its number, and cannot be opened.
        assert_eq!((shown[2].name.as_str(), shown[2].words.as_str(), shown[2].there), ("agent 4", "ended", false));
        let remembered = lines(&told[1..2], at(base, 1060), |_| None, |_| false);
        assert_eq!(remembered[0].name, "builder");
        // The ring that was told was cut at what a ring keeps: so is what a window keeps.
        let many: Vec<FeedEvent> = (10..280).map(|n| event(n, n as u32, "", FeedKind::Started, 0, None)).collect();
        take_told(&mut told, many, at(base, 1100));
        assert_eq!(told.len(), FEED_KEPT);
        assert_eq!(told[0].event.n, 279);
    }

    #[test]
    fn a_feed_says_itself_to_a_script_with_its_head_the_lines_it_shows_and_how_many_more_there_are() {
        let line = |n: u64, name: &str, words: &str, ago: &str, said: Option<&str>, there: bool| Line {
            n,
            pane: n as u32,
            name: name.to_string(),
            kind: FeedKind::Waiting,
            words: words.to_string(),
            ago: ago.to_string(),
            said: said.map(str::to_string),
            there,
            times: 1,
        };
        let mut feed = Feed {
            count: Count { working: 1, asking: 1, ..Count::default() },
            lines: vec![
                line(3, "reviewer", "waiting for you", "4s", Some("Run the tests?"), true),
                line(2, "builder", "finished in 4m", "6m", None, true),
                line(1, "agent 4", "ended", "15m", None, false),
            ],
        };
        assert_eq!(
            feed.describe("chat feed", 2),
            [
                "chat feed: 1 working, 1 needs you",
                "chat feed line: reviewer | waiting for you | 4s | said: Run the tests?",
                "chat feed line: builder | finished in 4m | 6m",
                "chat feed more: 1",
            ]
        );
        assert_eq!(feed.describe("sessions feed pane 1", 9)[3], "sessions feed pane 1 line: agent 4 | ended | 15m | gone");
        // A line that stands for a run says how many it counts, between what happened and how long ago.
        feed.lines[0].times = 25;
        assert_eq!(feed.describe("chat feed", 1)[1], "chat feed line: reviewer | waiting for you | \u{d7}25 | 4s | said: Run the tests?");
        assert!(Feed::default().describe("chat feed", 5).is_empty(), "a strip that is not drawn says nothing");
    }

    /// A line of a feed as the tests of `fold` want it: of `pane`, of one kind, the `n`th that happened.
    fn happened(n: u64, pane: u32, kind: FeedKind) -> Line {
        Line {
            n,
            pane,
            name: format!("pane {pane}"),
            kind,
            words: line_words(kind, None),
            ago: ago_words(60 - n),
            said: None,
            there: true,
            times: 1,
        }
    }

    /// What a folded feed is, to read in a test: the pane, the kind and how many, newest first.
    fn folded_as(lines: Vec<Line>) -> Vec<(u32, FeedKind, usize)> {
        fold(lines).into_iter().map(|line| (line.pane, line.kind, line.times)).collect()
    }

    #[test]
    fn what_one_pane_did_again_and_again_is_one_line_that_counts_it_and_says_what_the_newest_said() {
        let ask = |n: u64, said: &str| Line { said: Some(said.to_string()), ..happened(n, 7, FeedKind::Waiting) };
        let folded = fold(vec![ask(25, "Run the tests?"), ask(24, "Run the linter?"), ask(23, "Push?")]);
        assert_eq!(folded.len(), 1);
        let line = &folded[0];
        assert_eq!((line.times, line.n, line.words.as_str(), line.ago.as_str()), (3, 25, "waiting for you", "35s"), "the newest said it");
        assert_eq!(line.said.as_deref(), Some("Run the tests?"));
        assert_eq!(times_words(line.times).as_deref(), Some("\u{d7}3"));
        assert_eq!(times_words(1), None, "a line of one has no count");
        assert_eq!(times_words(0), None);
        assert_eq!(line.describe(), "pane 7 | waiting for you | \u{d7}3 | 35s | said: Run the tests?");
    }

    #[test]
    fn a_pane_that_goes_round_is_two_lines_however_many_rounds_it_went_and_two_panes_that_take_turns_are_not_folded() {
        // Twelve times it finished and asked again, newest first: it asked last and it finished first.
        let rounds: Vec<Line> = (1..=24u64).rev().map(|n| happened(n, 3, if n % 2 == 0 { FeedKind::Waiting } else { FeedKind::Finished })).collect();
        assert_eq!(folded_as(rounds), [(3, FeedKind::Waiting, 12), (3, FeedKind::Finished, 12)]);
        // Two panes that take turns: no line follows a line of its own pane, so none is a run.
        let turns: Vec<Line> = (1..=6u64).rev().map(|n| happened(n, (n % 2) as u32, FeedKind::Waiting)).collect();
        assert_eq!(folded_as(turns), [(0, FeedKind::Waiting, 1), (1, FeedKind::Waiting, 1), (0, FeedKind::Waiting, 1), (1, FeedKind::Waiting, 1), (0, FeedKind::Waiting, 1), (1, FeedKind::Waiting, 1)]);
    }

    #[test]
    fn a_run_ends_where_another_pane_speaks_and_the_order_is_the_order_it_happened_in() {
        let feed = vec![
            happened(7, 1, FeedKind::Waiting),
            happened(6, 1, FeedKind::Waiting),
            happened(5, 2, FeedKind::Finished),
            happened(4, 1, FeedKind::Waiting),
            happened(3, 1, FeedKind::Failed),
            happened(2, 1, FeedKind::Waiting),
            happened(1, 3, FeedKind::Ended),
        ];
        assert_eq!(
            folded_as(feed),
            [(1, FeedKind::Waiting, 2), (2, FeedKind::Finished, 1), (1, FeedKind::Waiting, 2), (1, FeedKind::Failed, 1), (3, FeedKind::Ended, 1)],
            "the second run of pane 1 counts its own two, and its failure stays a line of its own"
        );
        // A run that is folded stands where its newest line stood, so a folded feed is still newest first.
        let newest: Vec<u64> = fold(vec![happened(9, 1, FeedKind::Waiting), happened(8, 1, FeedKind::Waiting), happened(7, 2, FeedKind::Ended)]).iter().map(|line| line.n).collect();
        assert_eq!(newest, [9, 7]);
    }

    #[test]
    fn nothing_is_folded_in_a_feed_that_is_empty_or_has_each_line_of_its_own_and_a_fold_of_a_fold_is_the_same_fold() {
        assert!(fold(Vec::new()).is_empty());
        let single = vec![happened(3, 1, FeedKind::Waiting), happened(2, 2, FeedKind::Waiting), happened(1, 3, FeedKind::Waiting)];
        assert_eq!(fold(single.clone()), single);
        let run = vec![happened(4, 1, FeedKind::Waiting), happened(3, 1, FeedKind::Waiting), happened(2, 1, FeedKind::Finished), happened(1, 1, FeedKind::Waiting)];
        let once = fold(run);
        assert_eq!(fold(once.clone()), once);
        assert_eq!(once.iter().map(|line| line.times).sum::<usize>(), 4, "what was folded is all still counted");
    }

    #[cfg(feature = "offscreen")]
    #[test]
    fn a_steady_feed_says_now_for_every_line_and_finished_for_a_pane_that_took_a_while_and_keeps_all_else() {
        let slow = Line { words: line_words(FeedKind::Finished, Some(75)), ..happened(5, 1, FeedKind::Finished) };
        let ask = Line { said: Some("Run the tests?".to_string()), times: 12, ..happened(4, 2, FeedKind::Waiting) };
        assert_eq!((slow.words.as_str(), slow.ago.as_str()), ("finished in 1m", "55s"), "the clock moves what these two lines say");
        let shown = steady(vec![slow.clone(), ask.clone()]);
        assert_eq!((shown[0].words.as_str(), shown[0].ago.as_str()), ("finished", "now"));
        assert_eq!((shown[1].words.as_str(), shown[1].ago.as_str()), ("waiting for you", "now"));
        assert_eq!(shown[1].describe(), "pane 2 | waiting for you | \u{d7}12 | now | said: Run the tests?");
        assert_eq!((shown[0].n, shown[0].pane, shown[0].kind, shown[0].times), (slow.n, slow.pane, slow.kind, slow.times));
        assert_eq!((shown[1].said.clone(), shown[1].times), (ask.said.clone(), 12), "what the pane said and how many it did stay");
    }

    #[test]
    fn a_feed_shows_fifty_lines_of_what_it_kept_after_the_runs_are_folded() {
        let base = Instant::now();
        let event = |n: u64, pane: u32, kind: FeedKind| FeedEvent { n, pane, name: String::new(), kind, ago: 0, took: None, said: None };
        // One pane that went round seventy times is two lines, and sixty panes that said one thing each are sixty lines.
        let mut told = Vec::new();
        let mut events: Vec<FeedEvent> = (1..=60u64).map(|n| event(300 + n, 100 + n as u32, FeedKind::Ended)).collect();
        events.extend((1..=140u64).map(|n| event(n, 7, if n % 2 == 0 { FeedKind::Waiting } else { FeedKind::Finished })));
        take_told(&mut told, events, base);
        assert_eq!(told.len(), 200);
        let shown = lines(&told, base, |_| None, |_| true);
        assert_eq!(shown.len(), FEED_SHOWN, "no more than fifty lines are shown, and the sixty panes that ended are more");
        assert!(shown.iter().all(|line| line.pane > 100), "the newest are the panes that ended");
        let round = lines(&told[60..], base, |_| None, |_| true);
        assert_eq!(round.iter().map(|line| (line.kind, line.times)).collect::<Vec<_>>(), [(FeedKind::Waiting, 70), (FeedKind::Finished, 70)]);
    }

    #[test]
    fn the_command_has_the_presets_and_a_plan_and_no_roster_or_ask_queue_any_more() {
        let words = |list: &[&str]| list.iter().map(|word| word.to_string()).collect::<Vec<_>>();
        for gone in ["roster", "asks"] {
            let said = run_cli(&words(&[gone])).expect_err("a word that the command does not have");
            assert!(said.contains(&format!("unknown manager subcommand `{gone}`")), "{said}");
            assert!(!said.contains("roster|asks"), "the usage does not offer it: {said}");
        }
        let usage = run_cli(&words(&["--help"])).expect("usage");
        assert!(usage.contains("presets") && usage.contains("plan <PRESET>"), "{usage}");
        assert!(!usage.contains("roster") && !usage.contains("asks"), "{usage}");
        // What is left prints and starts nothing.
        let presets = run_cli(&words(&["presets"])).expect("presets");
        assert!(presets.contains("builder-reviewer") && presets.contains("lead-2-workers"), "{presets}");
        let plan = run_cli(&words(&["plan", "builder-reviewer", "--name", "pair", "--cwd", "/tmp/proj"])).expect("a plan");
        assert!(plan.contains("pair/builder") && plan.contains("pair/reviewer"), "{plan}");
    }

    #[test]
    fn team_rig_presets_build_starter_and_lead_workers_configs_and_launch_plans() {
        let all = TeamPreset::all();
        assert_eq!(all.len(), 2);

        // 1. Starter: Builder + Reviewer (2 seats)
        let starter = TeamPreset::by_name("Starter: Builder + Reviewer").unwrap();
        assert_eq!(starter.kind, PresetKind::BuilderReviewer);
        assert_eq!(starter.seats.len(), 2);
        let (rig1, plans1) = starter.launch_plan("pair", Product::Claude, "/tmp/proj");
        assert_eq!(rig1.name, "pair");
        assert_eq!(rig1.seats.len(), 2);
        assert_eq!(rig1.seats[0].name, "builder");
        assert!(rig1.seats[0].worktree);
        assert!(rig1.seats[0].prompt.as_deref().unwrap().contains(ROLE_DEV_BUILD));
        assert_eq!(rig1.seats[1].name, "reviewer");
        assert!(!rig1.seats[1].worktree);
        assert!(rig1.seats[1].prompt.as_deref().unwrap().contains(ROLE_DEV_REVIEW));
        assert_eq!(plans1.len(), 2);
        assert_eq!(plans1[0].name, "pair/builder");
        assert_eq!(plans1[1].name, "pair/reviewer");

        // 2. Lead + 2 Workers (3 seats) with mixed agent products
        let squad = TeamPreset::by_name("Lead + 2 Workers").unwrap();
        assert_eq!(squad.kind, PresetKind::LeadTwoWorkers);
        assert_eq!(squad.seats.len(), 3);
        let mut seat_products = BTreeMap::new();
        seat_products.insert("lead".to_string(), Product::Claude);
        seat_products.insert("worker-1".to_string(), Product::Codex);
        seat_products.insert("worker-2".to_string(), Product::Cursor);
        let rig2 = squad.to_rig_config_with_products("squad", &seat_products, Product::Claude, "/tmp/proj");
        assert_eq!(rig2.seats.len(), 3);
        assert_eq!(rig2.seats[0].name, "lead");
        assert_eq!(rig2.seats[0].run.as_deref(), Some("claude"));
        assert!(!rig2.seats[0].worktree);
        assert!(rig2.seats[0].prompt.as_deref().unwrap().contains(ROLE_DEV_LEAD));

        assert_eq!(rig2.seats[1].name, "worker-1");
        assert_eq!(rig2.seats[1].run.as_deref(), Some("codex"));
        assert!(rig2.seats[1].worktree);
        assert!(rig2.seats[1].prompt.as_deref().unwrap().contains(ROLE_DEV_BUILD));

        assert_eq!(rig2.seats[2].name, "worker-2");
        assert_eq!(rig2.seats[2].run.as_deref(), Some("cursor-agent"));
        assert!(rig2.seats[2].worktree);
        assert!(rig2.seats[2].prompt.as_deref().unwrap().contains(ROLE_DEV_BUILD));
    }
}

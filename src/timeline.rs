//! The data model of the Agents Timeline: lanes, runs, hand-off links and horizontal layout.
//!
//! This module turns the window's agent seats and per-session manager feeds into a pure value (`Timeline`) without reading
//! the clock or importing `gpui` or `rail`. The caller passes `now` and the ordered `Seat` slice so that every calculation
//! is deterministic and testable in the headless build shape as well as the window.

use crate::manager::{Count, FEED_KEPT, Told};
use crate::wire::{AgentState, FeedEvent, FeedKind};
use std::time::{Duration, Instant};

/// The `(machine, pane)` key that identifies a seat or a feed owner (`None` for the local computer).
pub type Key = (Option<String>, u32);

/// Sentinel pane id for a seat representing a computer that cannot be reached (matches `rail::UNREACHABLE` without importing `rail`).
pub const UNREACHABLE: u32 = 0x7fff_ffff;

/// Maximum length in characters of a single-line run title.
pub const RUN_TITLE: usize = 80;

/// Default horizontal scale of the timeline track in points per minute.
pub const PX_PER_MIN: f32 = 18.0;

/// Least width in points of a run pill (wide enough for one status icon).
pub const MIN_PILL_PT: f32 = 28.0;

/// Width in points of the left-edge fade zone where runs cross the window boundary or have an unknown start.
pub const LEFT_FADE_PT: f32 = 37.0;

/// Width in points of the normal lane label column.
#[cfg(test)]
pub const LABEL_PT: f32 = 128.0;

/// Width in points of the compact lane label column when the panel is narrow.
pub const COMPACT_LABEL_PT: f32 = 36.0;

/// Horizontal padding and right-hand breathing room reserved outside the track when sizing the time window.
pub const TRACK_GUTTER_PT: f32 = 56.0;

/// Least pill width in points at which a run's title text is drawn beside its icon.
pub const TEXT_MIN_PT: f32 = 48.0;

/// The state of an agent lane or of an individual run stretch on the timeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pill {
    Running,
    Needs,
    Done,
    Failed,
    Idle,
}

impl Pill {
    /// Short lowercase word used in `describe` output and accessibility labels.
    pub fn word(self) -> &'static str {
        match self {
            Pill::Running => "running",
            Pill::Needs => "needs",
            Pill::Done => "done",
            Pill::Failed => "failed",
            Pill::Idle => "idle",
        }
    }

    /// Maps a wire `AgentState` into the timeline's `Pill` vocabulary.
    pub fn from_agent_state(state: Option<AgentState>) -> Self {
        match state {
            Some(AgentState::Working) => Pill::Running,
            Some(AgentState::Waiting) => Pill::Needs,
            Some(AgentState::Done) => Pill::Done,
            Some(AgentState::Error) => Pill::Failed,
            None => Pill::Idle,
        }
    }
}

/// One agent seat supplied by the window in display order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seat {
    pub key: Key,
    pub name: String,
    pub mark: String,
    pub seat: Option<String>,
    pub place: Option<String>,
    pub state: Pill,
    pub for_secs: u64,
    pub task: Option<String>,
    pub model: Option<String>,
    pub outside: bool,
}

/// A contiguous stretch of work or waiting on a lane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    /// When this stretch began (`None` when the protocol did not record a start time, as for `Failed`).
    pub began: Option<Instant>,
    /// When this stretch ended (`None` while the stretch is still going on at `now`).
    pub ended: Option<Instant>,
    pub state: Pill,
    /// Single-line summary capped at `RUN_TITLE` characters.
    pub title: String,
    /// Optional final output or error excerpt carried from the feed event.
    pub said: Option<String>,
    /// True only when the start of the whole turn was told by the protocol (false for failed turns and split wait/work stretches).
    pub whole: bool,
    /// When the run entered its current `state`.
    pub state_since: Option<Instant>,
}

impl Run {
    /// The start of the turn when the whole turn's duration is known, or `None` when the turn's start was not told.
    #[cfg(test)]
    pub fn turn_began(&self) -> Option<Instant> {
        if self.whole { self.began } else { None }
    }
}

/// One horizontal swimlane in the timeline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lane {
    pub key: Key,
    pub name: String,
    pub mark: String,
    pub seat: Option<String>,
    pub place: Option<String>,
    pub model: Option<String>,
    pub state: Pill,
    pub runs: Vec<Run>,
}

/// What kind of recorded event connects two runs across lanes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    Started,
}

/// A directed connector from `(parent_lane, parent_run)` to `(child_lane, child_run)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub from: (usize, usize),
    pub to: (usize, usize),
    pub kind: LinkKind,
}

/// Horizontal placement of one `Run` inside a track of `track_pt` points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub lane: usize,
    pub run: usize,
    pub x0: f32,
    pub x1: f32,
    pub text_fits: bool,
    pub open_left: bool,
    pub fade_pt: f32,
    pub in_fade: bool,
}

/// Complete timeline snapshot built from seats and manager feeds at a given `now`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Timeline {
    pub lanes: Vec<Lane>,
    pub links: Vec<Link>,
    pub now: Instant,
    pub window: u32,
    pub memory_from: Option<Instant>,
    pub counts: Count,
}

/// Collapses newlines and runs of whitespace into single spaces and caps the string at `max_chars` characters.
fn one_line(text: &str, max_chars: usize) -> String {
    let collapsed: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() <= max_chars {
        return collapsed;
    }
    if max_chars == 0 {
        return String::new();
    }
    let mut out = crate::graphemes::head(&collapsed, max_chars - 1).to_string();
    out.push('…');
    out
}

/// What a lane says under its name. A lane whose name is its product (a tab that was never named: `Codex` over `Codex`) says nothing that
/// tells it from the others of its product, so what comes under it is what it is at, the line that the card of the Board tells
/// (`Needs you: Drop the legacy table?`), else the folder it works in, else, with nothing else to tell, what it is, as before. A lane
/// that has a name keeps saying what it is: its name already tells it from the rest. Names are the same when only blanks and case differ.
pub fn lane_second_line(name: &str, product: &str, task: Option<&str>, folder: Option<&str>) -> String {
    fn said(text: Option<&str>) -> Option<&str> {
        text.map(str::trim).filter(|text| !text.is_empty())
    }
    if name.trim().to_lowercase() != product.trim().to_lowercase() {
        return product.to_string();
    }
    said(task).or(said(folder)).unwrap_or(product).to_string()
}

/// How many whole minutes (a multiple of 5, at least 10) fit at 18 pt a minute inside a panel of `width_pt` with `label_pt` reserved for labels.
pub fn window_for(width_pt: f32, label_pt: f32) -> u32 {
    let track_pt = (width_pt - label_pt - TRACK_GUTTER_PT).max(0.0);
    let raw_mins = (track_pt / PX_PER_MIN).floor() as u32;
    let rounded = (raw_mins / 5) * 5;
    rounded.max(10)
}

impl Timeline {
    /// Builds a `Timeline` from the window's ordered `seats` and `(parent_key, told_slice)` feeds at `now` over `window` minutes.
    pub fn build(now: Instant, seats: &[Seat], feeds: &[(Key, &[Told])], window: u32) -> Self {
        let window_mins = window.max(1);
        let window_dur = Duration::from_secs(u64::from(window_mins) * 60);
        let window_start = now.checked_sub(window_dur).unwrap_or(now);

        // `memory_from` is the oldest line kept when any feed is at its cap of `FEED_KEPT`, and `None` otherwise.
        let mut memory_from: Option<Instant> = None;
        for (_, told) in feeds {
            if told.len() >= FEED_KEPT
                && let Some(oldest) = told.iter().map(|t| t.at).min()
            {
                memory_from = Some(match memory_from {
                    Some(prev) => prev.min(oldest),
                    None => oldest,
                });
            }
        }

        let mut lanes = Vec::new();
        let mut counts = Count::default();
        // Record `(lane_index, child_pane_runs_events)` and parent `Started` events for link building.
        let mut started_events: Vec<(Key, Key, Instant)> = Vec::new();
        let mut seen_started: Vec<(Option<String>, u64)> = Vec::new();

        for (feed_key, told) in feeds {
            for item in *told {
                if item.event.kind == FeedKind::Started {
                    let dedup_id = (feed_key.0.clone(), item.event.n);
                    if !seen_started.contains(&dedup_id) {
                        seen_started.push(dedup_id);
                        let child_key = (feed_key.0.clone(), item.event.pane);
                        started_events.push((feed_key.clone(), child_key, item.at));
                    }
                }
            }
        }

        for seat in seats {
            if seat.outside || seat.key.1 == UNREACHABLE {
                continue;
            }

            // Collect all feed lines for this seat's `(machine, pane)` across feeds, in chronological order.
            let mut pane_told: Vec<&Told> = Vec::new();
            let mut seen_n: Vec<u64> = Vec::new();
            for (feed_key, told) in feeds {
                if feed_key.0 != seat.key.0 {
                    continue;
                }
                for item in *told {
                    if item.event.pane == seat.key.1 && !seen_n.contains(&item.event.n) {
                        seen_n.push(item.event.n);
                        pane_told.push(item);
                    }
                }
            }
            pane_told.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.event.n.cmp(&b.event.n)));

            let mut runs: Vec<Run> = Vec::new();
            let mut pending_wait: Option<(Instant, String, Option<String>)> = None;

            for item in pane_told {
                let ev: &FeedEvent = &item.event;
                let said = ev.said.as_deref().map(|s| one_line(s, RUN_TITLE)).filter(|s| !s.is_empty());
                let summary = match &said {
                    Some(text) => text.clone(),
                    None => one_line(
                        seat.task.as_deref().unwrap_or(if ev.name.is_empty() { &seat.name } else { &ev.name }),
                        RUN_TITLE,
                    ),
                };

                match ev.kind {
                    FeedKind::Started => {
                        pending_wait = None;
                    }
                    FeedKind::Waiting => {
                        pending_wait = Some((item.at, summary, said));
                    }
                    FeedKind::Finished => {
                        let ended = item.at;
                        let began = ev.took.map(|secs| ended.checked_sub(Duration::from_secs(secs)).unwrap_or(ended));
                        if let Some((wait_at, wait_title, wait_said)) = pending_wait.take() {
                            if let Some(fin_began) = began
                                && fin_began > wait_at
                            {
                                runs.push(Run {
                                    began: Some(wait_at),
                                    ended: Some(fin_began),
                                    state: Pill::Needs,
                                    title: wait_title,
                                    said: wait_said,
                                    whole: false,
                                    state_since: Some(wait_at),
                                });
                                runs.push(Run {
                                    began: Some(fin_began),
                                    ended: Some(ended),
                                    state: Pill::Done,
                                    title: summary,
                                    said,
                                    whole: false,
                                    state_since: Some(ended),
                                });
                            } else {
                                // The agent did not restart its clock after the answer (`[u]` in study 4.1):
                                // draw one whole pill from `ended - took` and no amber stretch.
                                runs.push(Run {
                                    began,
                                    ended: Some(ended),
                                    state: Pill::Done,
                                    title: summary,
                                    said,
                                    whole: began.is_some(),
                                    state_since: Some(ended),
                                });
                            }
                        } else {
                            runs.push(Run {
                                began,
                                ended: Some(ended),
                                state: Pill::Done,
                                title: summary,
                                said,
                                whole: began.is_some(),
                                state_since: Some(ended),
                            });
                        }
                    }
                    FeedKind::Failed => {
                        pending_wait = None;
                        runs.push(Run {
                            began: None,
                            ended: Some(item.at),
                            state: Pill::Failed,
                            title: summary,
                            said,
                            whole: false,
                            state_since: Some(item.at),
                        });
                    }
                    FeedKind::Ended => {
                        pending_wait = None;
                    }
                }
            }

            // Append the live stretch from `seat.state` if the agent is running or waiting right now.
            let live_title = one_line(seat.task.as_deref().unwrap_or(&seat.name), RUN_TITLE);
            let lane_state = match seat.state {
                Pill::Running => {
                    counts.working += 1;
                    let run_began = now.checked_sub(Duration::from_secs(seat.for_secs)).unwrap_or(now);
                    if let Some((wait_at, wait_title, wait_said)) = pending_wait.take()
                        && wait_at < run_began
                    {
                        runs.push(Run {
                            began: Some(wait_at),
                            ended: Some(run_began),
                            state: Pill::Needs,
                            title: wait_title,
                            said: wait_said,
                            whole: false,
                            state_since: Some(wait_at),
                        });
                        runs.push(Run {
                            began: Some(run_began),
                            ended: None,
                            state: Pill::Running,
                            title: live_title,
                            said: None,
                            whole: false,
                            state_since: Some(run_began),
                        });
                    } else {
                        runs.push(Run {
                            began: Some(run_began),
                            ended: None,
                            state: Pill::Running,
                            title: live_title,
                            said: None,
                            whole: true,
                            state_since: Some(run_began),
                        });
                    }
                    Pill::Running
                }
                Pill::Needs => {
                    counts.asking += 1;
                    let wait_began = now.checked_sub(Duration::from_secs(seat.for_secs)).unwrap_or(now);
                    let (state_since, title, said) = match pending_wait.take() {
                        Some((wait_at, wait_title, wait_said)) => (Some(wait_at), wait_title, wait_said),
                        None => (Some(wait_began), live_title, None),
                    };
                    runs.push(Run {
                        began: Some(wait_began),
                        ended: None,
                        state: Pill::Needs,
                        title,
                        said,
                        whole: false,
                        state_since,
                    });
                    Pill::Needs
                }
                // The last run ended badly and none has begun since: the lane says so, as the card of the Board does, until the agent
                // runs again (then its seat is `Running` and the lane is a live one). It is not folded into `Idle`: a failure that
                // looks like a rest is the one thing a cockpit must not show.
                Pill::Failed => Pill::Failed,
                // Two states of a lane at rest, as every other list of agents has them (`Look::Done`, `Look::Idle`): an agent that ended its
                // turn well is `Done`, and one that has said nothing (no turn behind it yet) is `Idle`. The lane's chip says which, so a
                // finished agent is not `Idle` here and `Done` in the Sessions list (S3-6).
                Pill::Done => Pill::Done,
                Pill::Idle => Pill::Idle,
            };

            // Keep only runs that fall inside or cross `[window_start, now]`. Runs that cross `window_start`
            // keep `began` as told so that `layout` can clamp `x0` and report `in_fade`.
            runs.retain(|run| match run.ended {
                None => true,
                Some(ended) => {
                    if ended < window_start {
                        false
                    } else if ended == window_start {
                        run.began.is_none_or(|began| began >= window_start)
                    } else {
                        true
                    }
                }
            });

            lanes.push(Lane {
                key: seat.key.clone(),
                name: seat.name.clone(),
                mark: seat.mark.clone(),
                seat: seat.seat.clone(),
                place: seat.place.clone(),
                model: seat.model.clone(),
                state: lane_state,
                runs,
            });
        }

        // Build links from `Started` events where both parent and child lanes exist and the child has a run after `Started`.
        let mut links: Vec<Link> = Vec::new();
        for (parent_key, child_key, started_at) in started_events {
            if parent_key == child_key {
                continue;
            }
            let Some(from_lane) = lanes.iter().position(|lane| lane.key == parent_key) else {
                continue;
            };
            let Some(to_lane) = lanes.iter().position(|lane| lane.key == child_key) else {
                continue;
            };
            if lanes[from_lane].runs.is_empty() || lanes[to_lane].runs.is_empty() {
                continue;
            }
            // The child run is the first run on the child lane that is active at or after `started_at`.
            let Some(to_run) = lanes[to_lane].runs.iter().position(|run| {
                let end = run.ended.unwrap_or(now);
                end >= started_at
            }) else {
                continue;
            };
            // The parent run is the latest run on the parent lane that began at or before `started_at` (or the first run).
            let from_run = lanes[from_lane]
                .runs
                .iter()
                .rposition(|run| run.began.or(run.ended).is_none_or(|t| t <= started_at))
                .unwrap_or(0);

            let link = Link {
                from: (from_lane, from_run),
                to: (to_lane, to_run),
                kind: LinkKind::Started,
            };
            if !links.contains(&link) {
                links.push(link);
            }
        }

        Timeline {
            lanes,
            links,
            now,
            window: window_mins,
            memory_from,
            counts,
        }
    }

    /// Places every run across all lanes into horizontal track coordinates `[x0, x1]` within `0.0..=track_pt`.
    pub fn layout(&self, track_pt: f32, px_per_min: f32) -> Vec<Placed> {
        let track = track_pt.max(MIN_PILL_PT);
        let scale = if px_per_min > 0.0 { px_per_min } else { PX_PER_MIN };
        let window_secs = f64::from(self.window.max(1)) * 60.0;
        let window_start = self.now.checked_sub(Duration::from_secs(u64::from(self.window.max(1)) * 60)).unwrap_or(self.now);

        let x_of = |at: Instant| -> f32 {
            let ago_secs = self.now.checked_duration_since(at).unwrap_or(Duration::ZERO).as_secs_f64();
            let mins_from_left = ((window_secs - ago_secs) / 60.0).clamp(0.0, window_secs / 60.0);
            (mins_from_left as f32 * scale).clamp(0.0, track)
        };

        let mut out = Vec::new();
        for (lane_idx, lane) in self.lanes.iter().enumerate() {
            for (run_idx, run) in lane.runs.iter().enumerate() {
                let end_at = run.ended.unwrap_or(self.now);
                let mut x1 = x_of(end_at);
                let raw_x0 = match run.began {
                    Some(began) => x_of(began),
                    None => (x1 - MIN_PILL_PT).max(0.0),
                };
                let mut x0 = raw_x0.min(x1);
                if x1 - x0 < MIN_PILL_PT {
                    if x0 + MIN_PILL_PT <= track {
                        x1 = x0 + MIN_PILL_PT;
                    } else {
                        x1 = track;
                        x0 = (track - MIN_PILL_PT).max(0.0);
                    }
                }
                let width = x1 - x0;
                let text_fits = width >= TEXT_MIN_PT && !run.title.is_empty();
                let crossed_left = run.began.is_some_and(|began| began < window_start);
                // A stretch has an open left edge when its start was not told (`began.is_none()`), when it is a waiting
                // stretch whose turn start before the wait is unknown, or when it was cut by the window's left edge.
                let open_left = run.began.is_none() || crossed_left || (run.state == Pill::Needs && !run.whole);
                let in_fade = x0 < LEFT_FADE_PT || open_left;

                out.push(Placed {
                    lane: lane_idx,
                    run: run_idx,
                    x0,
                    x1,
                    text_fits,
                    open_left,
                    fade_pt: LEFT_FADE_PT,
                    in_fade,
                });
            }
        }
        out
    }

    /// Plain-text lines for a script's `describe` step (`timeline lanes: N`, `timeline lane ...`, `timeline link: ...`).
    pub fn describe(&self) -> Vec<String> {
        let mut lines = Vec::with_capacity(1 + self.lanes.len() + self.links.len());
        lines.push(format!("timeline lanes: {}", self.lanes.len()));
        for (i, lane) in self.lanes.iter().enumerate() {
            let body = if lane.runs.is_empty() {
                lane.state.word().to_string()
            } else {
                lane.runs
                    .iter()
                    .map(|run| {
                        let word = run.state.word();
                        match run.began {
                            Some(began) => {
                                let end = run.ended.unwrap_or(self.now);
                                let secs = end.checked_duration_since(began).unwrap_or(Duration::ZERO).as_secs();
                                // To the nearest minute from a minute on: a bar that said seconds would be wrong by the time it was read.
                                let secs = if secs < 60 { secs } else { (secs + 30) / 60 * 60 };
                                format!("{word} {}", crate::elapsed::span(secs))
                            }
                            None => word.to_string(),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            lines.push(format!("timeline lane {} {}: {body}", i + 1, lane.name));
        }
        for link in &self.links {
            if let (Some(from_lane), Some(to_lane)) = (self.lanes.get(link.from.0), self.lanes.get(link.to.0)) {
                lines.push(format!(
                    "timeline link: {} run {} -> {} run {}",
                    from_lane.name,
                    link.from.1 + 1,
                    to_lane.name,
                    link.to.1 + 1
                ));
            }
        }
        lines
    }

    /// The study clip's four-lane story at fixed seconds from `now` (Researcher, Writer, Reviewer, Ops; one that asks,
    /// one that failed, two hand-offs). Used by unit tests and by the offscreen golden scene.
    #[cfg(any(test, feature = "offscreen"))]
    pub fn sample(now: Instant) -> Self {
        let m = |mins: u64| now.checked_sub(Duration::from_secs(mins * 60)).unwrap_or(now);
        let seats = vec![
            Seat {
                key: (None, 1),
                name: "Researcher".into(),
                mark: "claude".into(),
                seat: Some("claude · main".into()),
                place: Some("cursio/main".into()),
                state: Pill::Running,
                for_secs: 11 * 60,
                task: Some("Trace session restore edge cases".into()),
                model: None,
                outside: false,
            },
            Seat {
                key: (None, 2),
                name: "Writer".into(),
                mark: "codex".into(),
                seat: Some("codex · docs".into()),
                place: Some("cursio/docs".into()),
                state: Pill::Done,
                for_secs: 4 * 60,
                task: Some("Draft migration guide".into()),
                model: None,
                outside: false,
            },
            Seat {
                key: (None, 3),
                name: "Reviewer".into(),
                mark: "cursor".into(),
                seat: Some("cursor · review".into()),
                place: Some("cursio/review".into()),
                state: Pill::Needs,
                for_secs: 2 * 60,
                task: Some("Approve public API changes?".into()),
                model: None,
                outside: false,
            },
            Seat {
                key: (None, 4),
                name: "Ops".into(),
                mark: "opencode".into(),
                seat: Some("opencode · ci".into()),
                place: Some("cursio/ci".into()),
                state: Pill::Failed,
                for_secs: 7 * 60,
                task: None,
                model: None,
                outside: false,
            },
        ];

        let researcher_feed = vec![
            Told {
                event: FeedEvent {
                    n: 1,
                    pane: 1,
                    name: "Researcher".into(),
                    kind: FeedKind::Finished,
                    ago: 20 * 60,
                    took: Some(9 * 60),
                    said: Some("Map session list and resume flow".into()),
                },
                at: m(20),
            },
            Told {
                event: FeedEvent {
                    n: 2,
                    pane: 2,
                    name: "Writer".into(),
                    kind: FeedKind::Started,
                    ago: 20 * 60,
                    took: None,
                    said: None,
                },
                at: m(20),
            },
        ];

        let writer_feed = vec![
            Told {
                event: FeedEvent {
                    n: 3,
                    pane: 2,
                    name: "Writer".into(),
                    kind: FeedKind::Waiting,
                    ago: 14 * 60,
                    took: None,
                    said: Some("Which config key names the default agent?".into()),
                },
                at: m(14),
            },
            Told {
                event: FeedEvent {
                    n: 4,
                    pane: 2,
                    name: "Writer".into(),
                    kind: FeedKind::Finished,
                    ago: 4 * 60,
                    took: Some(8 * 60),
                    said: Some("Draft migration guide".into()),
                },
                at: m(4),
            },
            Told {
                event: FeedEvent {
                    n: 5,
                    pane: 3,
                    name: "Reviewer".into(),
                    kind: FeedKind::Started,
                    ago: 4 * 60,
                    took: None,
                    said: None,
                },
                at: m(4),
            },
        ];

        let ops_feed = vec![Told {
            event: FeedEvent {
                n: 6,
                pane: 4,
                name: "Ops".into(),
                kind: FeedKind::Failed,
                ago: 7 * 60,
                took: None,
                said: Some("Smoke gate exited with code 1".into()),
            },
            at: m(7),
        }];

        let feeds: Vec<(Key, &[Told])> = vec![
            ((None, 1), &researcher_feed),
            ((None, 2), &writer_feed),
            ((None, 4), &ops_feed),
        ];

        Self::build(now, &seats, &feeds, 30)
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod tests {
    use super::*;

    fn base_time() -> Instant {
        Instant::now()
    }

    fn seat(pane: u32, name: &str, mark: &str, state: Pill, for_secs: u64, task: Option<&str>) -> Seat {
        Seat {
            key: (None, pane),
            name: name.to_string(),
            mark: mark.to_string(),
            seat: Some(format!("{mark} · main")),
            place: Some("cursio/main".to_string()),
            state,
            for_secs,
            task: task.map(str::to_string),
            model: None,
            outside: false,
        }
    }

    #[test]
    fn running_and_waiting_agents_take_their_start_from_for_secs() {
        let now = base_time();
        let seats = vec![
            seat(1, "Researcher", "claude", Pill::Running, 11 * 60, Some("Trace session restore")),
            seat(3, "Reviewer", "cursor", Pill::Needs, 2 * 60, Some("Approve API changes?")),
        ];
        let tl = Timeline::build(now, &seats, &[], 30);

        assert_eq!(tl.lanes.len(), 2);
        assert_eq!(tl.counts.working, 1);
        assert_eq!(tl.counts.asking, 1);

        let r = &tl.lanes[0];
        assert_eq!(r.name, "Researcher");
        assert_eq!(r.state, Pill::Running);
        assert_eq!(r.runs.len(), 1);
        assert_eq!(r.runs[0].began, now.checked_sub(Duration::from_secs(11 * 60)));
        assert_eq!(r.runs[0].ended, None);
        assert_eq!(r.runs[0].state, Pill::Running);
        assert!(r.runs[0].whole);

        let rev = &tl.lanes[1];
        assert_eq!(rev.name, "Reviewer");
        assert_eq!(rev.state, Pill::Needs);
        assert_eq!(rev.runs.len(), 1);
        assert_eq!(rev.runs[0].began, now.checked_sub(Duration::from_secs(2 * 60)));
        assert_eq!(rev.runs[0].ended, None);
        assert_eq!(rev.runs[0].state, Pill::Needs);
    }

    #[test]
    fn finished_failed_and_waiting_before_finished_follow_protocol_rules() {
        let now = base_time();
        let m = |mins: u64| now.checked_sub(Duration::from_secs(mins * 60)).unwrap();

        // 1. Plain Finished { took }: began = ended - took, whole = true.
        // 2. Failed: ended = told.at, began = None, state = Failed, drawn at least width with open left edge.
        // 3. Waiting followed by Finished where ended - took > waiting.at: amber stretch [wait, ended - took],
        //    then done stretch [ended - took, ended], and turn_began() is None (whole = false).
        // 4. Waiting followed by Finished where ended - took <= waiting.at (clock not restarted): one whole pill
        //    from ended - took and no amber stretch.
        let seats = vec![
            seat(1, "Researcher", "claude", Pill::Done, 20 * 60, None),
            seat(2, "Writer", "codex", Pill::Done, 4 * 60, None),
            seat(3, "Reviewer", "cursor", Pill::Done, 3 * 60, None),
            seat(4, "Ops", "opencode", Pill::Failed, 7 * 60, None),
        ];

        let feed = vec![
            Told {
                event: FeedEvent {
                    n: 1,
                    pane: 1,
                    name: "Researcher".into(),
                    kind: FeedKind::Finished,
                    ago: 20 * 60,
                    took: Some(9 * 60),
                    said: Some("Mapped session list".into()),
                },
                at: m(20),
            },
            Told {
                event: FeedEvent {
                    n: 2,
                    pane: 2,
                    name: "Writer".into(),
                    kind: FeedKind::Waiting,
                    ago: 14 * 60,
                    took: None,
                    said: Some("Which default key?".into()),
                },
                at: m(14),
            },
            Told {
                event: FeedEvent {
                    n: 3,
                    pane: 2,
                    name: "Writer".into(),
                    kind: FeedKind::Finished,
                    ago: 4 * 60,
                    took: Some(8 * 60),
                    said: Some("Wrote migration guide".into()),
                },
                at: m(4),
            },
            Told {
                event: FeedEvent {
                    n: 4,
                    pane: 3,
                    name: "Reviewer".into(),
                    kind: FeedKind::Waiting,
                    ago: 10 * 60,
                    took: None,
                    said: Some("Proceed with check?".into()),
                },
                at: m(10),
            },
            Told {
                event: FeedEvent {
                    n: 5,
                    pane: 3,
                    name: "Reviewer".into(),
                    kind: FeedKind::Finished,
                    ago: 3 * 60,
                    took: Some(12 * 60),
                    said: Some("Checked all targets".into()),
                },
                at: m(3),
            },
            Told {
                event: FeedEvent {
                    n: 6,
                    pane: 4,
                    name: "Ops".into(),
                    kind: FeedKind::Failed,
                    ago: 7 * 60,
                    took: None,
                    said: Some("Gate exited with code 1".into()),
                },
                at: m(7),
            },
        ];

        let tl = Timeline::build(now, &seats, &[((None, 1), &feed)], 30);

        // Researcher: single whole Finished pill.
        let r_runs = &tl.lanes[0].runs;
        assert_eq!(r_runs.len(), 1);
        assert_eq!(r_runs[0].state, Pill::Done);
        assert_eq!(r_runs[0].ended, Some(m(20)));
        assert_eq!(r_runs[0].began, Some(m(29)));
        assert!(r_runs[0].whole);
        assert_eq!(r_runs[0].turn_began(), Some(m(29)));

        // Writer: Waiting at m(14), Finished at m(4) with took=8m -> fin_began = m(12) > m(14).
        // Amber stretch [m(14), m(12)] + Done stretch [m(12), m(4)], turn start is None.
        let w_runs = &tl.lanes[1].runs;
        assert_eq!(w_runs.len(), 2);
        assert_eq!(w_runs[0].state, Pill::Needs);
        assert_eq!(w_runs[0].began, Some(m(14)));
        assert_eq!(w_runs[0].ended, Some(m(12)));
        assert!(!w_runs[0].whole);
        assert_eq!(w_runs[0].turn_began(), None);
        assert_eq!(w_runs[1].state, Pill::Done);
        assert_eq!(w_runs[1].began, Some(m(12)));
        assert_eq!(w_runs[1].ended, Some(m(4)));
        assert!(!w_runs[1].whole);
        assert_eq!(w_runs[1].turn_began(), None);

        // Reviewer: Waiting at m(10), Finished at m(3) with took=12m -> fin_began = m(15) <= m(10).
        // Clock was not restarted after answer: one whole Done pill from m(15) to m(3), no amber stretch.
        let rev_runs = &tl.lanes[2].runs;
        assert_eq!(rev_runs.len(), 1);
        assert_eq!(rev_runs[0].state, Pill::Done);
        assert_eq!(rev_runs[0].began, Some(m(15)));
        assert_eq!(rev_runs[0].ended, Some(m(3)));
        assert!(rev_runs[0].whole);
        assert_eq!(rev_runs[0].turn_began(), Some(m(15)));

        // Ops: Failed has no took -> ended = m(7), began = None, drawn at MIN_PILL_PT with open left edge.
        let ops_runs = &tl.lanes[3].runs;
        assert_eq!(ops_runs.len(), 1);
        assert_eq!(ops_runs[0].state, Pill::Failed);
        assert_eq!(ops_runs[0].began, None);
        assert_eq!(ops_runs[0].ended, Some(m(7)));
        assert!(!ops_runs[0].whole);

        let placed = tl.layout(540.0, PX_PER_MIN);
        let ops_placed = placed.iter().find(|p| p.lane == 3 && p.run == 0).unwrap();
        assert!((ops_placed.x1 - ops_placed.x0 - MIN_PILL_PT).abs() < 0.01);
        assert!(ops_placed.open_left);
    }

    #[test]
    fn started_links_parent_to_child_first_run_and_skips_gone_panes() {
        let now = base_time();
        let m = |mins: u64| now.checked_sub(Duration::from_secs(mins * 60)).unwrap();

        let seats = vec![
            seat(1, "Researcher", "claude", Pill::Running, 5 * 60, None),
            seat(2, "Writer", "codex", Pill::Running, 10 * 60, None),
        ];
        let researcher_feed = vec![
            Told {
                event: FeedEvent {
                    n: 1,
                    pane: 1,
                    name: "Researcher".into(),
                    kind: FeedKind::Finished,
                    ago: 12 * 60,
                    took: Some(6 * 60),
                    said: Some("Initial notes".into()),
                },
                at: m(12),
            },
            Told {
                event: FeedEvent {
                    n: 2,
                    pane: 2,
                    name: "Writer".into(),
                    kind: FeedKind::Started,
                    ago: 10 * 60,
                    took: None,
                    said: None,
                },
                at: m(10),
            },
            // Child pane 99 is gone (no seat in `seats`): must make no link.
            Told {
                event: FeedEvent {
                    n: 3,
                    pane: 99,
                    name: "Gone".into(),
                    kind: FeedKind::Started,
                    ago: 8 * 60,
                    took: None,
                    said: None,
                },
                at: m(8),
            },
        ];

        let tl = Timeline::build(now, &seats, &[((None, 1), &researcher_feed)], 30);
        assert_eq!(
            tl.links,
            vec![Link {
                from: (0, 0),
                to: (1, 0),
                kind: LinkKind::Started,
            }]
        );
    }

    #[test]
    fn window_drops_older_runs_and_cuts_crossing_runs_at_left_edge() {
        let now = base_time();
        let m = |mins: u64| now.checked_sub(Duration::from_secs(mins * 60)).unwrap();

        let seats = vec![seat(1, "Researcher", "claude", Pill::Idle, 0, None)];
        let feed = vec![
            // Ended at 35m ago (outside 30m window): dropped.
            Told {
                event: FeedEvent {
                    n: 1,
                    pane: 1,
                    name: "Researcher".into(),
                    kind: FeedKind::Finished,
                    ago: 35 * 60,
                    took: Some(5 * 60),
                    said: Some("Too old".into()),
                },
                at: m(35),
            },
            // Began at 34m ago, ended at 24m ago (crosses the 30m left edge): kept with `began` as told,
            // and cut at x0 = 0 in `layout`.
            Told {
                event: FeedEvent {
                    n: 2,
                    pane: 1,
                    name: "Researcher".into(),
                    kind: FeedKind::Finished,
                    ago: 24 * 60,
                    took: Some(10 * 60),
                    said: Some("Crosses left edge".into()),
                },
                at: m(24),
            },
        ];

        let tl = Timeline::build(now, &seats, &[((None, 1), &feed)], 30);
        assert_eq!(tl.lanes[0].runs.len(), 1);
        assert_eq!(tl.lanes[0].runs[0].began, Some(m(34)));
        assert_eq!(tl.lanes[0].runs[0].ended, Some(m(24)));

        let placed = tl.layout(30.0 * PX_PER_MIN, PX_PER_MIN);
        assert_eq!(placed.len(), 1);
        assert_eq!(placed[0].x0, 0.0);
        assert!((placed[0].x1 - 6.0 * PX_PER_MIN).abs() < 0.01);
        assert!(placed[0].open_left);
        assert!(placed[0].in_fade);
        assert_eq!(placed[0].fade_pt, LEFT_FADE_PT);

        assert_eq!(window_for(724.0, LABEL_PT), 30);
        assert_eq!(window_for(960.0, LABEL_PT), 40);
        assert_eq!(window_for(220.0, COMPACT_LABEL_PT), 10);
    }

    #[test]
    fn memory_from_is_oldest_line_only_when_feed_is_at_cap() {
        let now = base_time();
        let seats = vec![seat(1, "Researcher", "claude", Pill::Running, 60, None)];

        let short_feed: Vec<Told> = (0..(FEED_KEPT - 1))
            .map(|i| Told {
                event: FeedEvent {
                    n: i as u64 + 1,
                    pane: 1,
                    name: "Researcher".into(),
                    kind: FeedKind::Finished,
                    ago: (i as u64 + 1) * 10,
                    took: Some(5),
                    said: None,
                },
                at: now.checked_sub(Duration::from_secs((i as u64 + 1) * 10)).unwrap(),
            })
            .collect();
        let tl_short = Timeline::build(now, &seats, &[((None, 1), &short_feed)], 30);
        assert_eq!(tl_short.memory_from, None);

        let mut capped_feed = short_feed;
        let oldest_at = now.checked_sub(Duration::from_secs(FEED_KEPT as u64 * 10)).unwrap();
        capped_feed.push(Told {
            event: FeedEvent {
                n: FEED_KEPT as u64,
                pane: 1,
                name: "Researcher".into(),
                kind: FeedKind::Finished,
                ago: FEED_KEPT as u64 * 10,
                took: Some(5),
                said: None,
            },
            at: oldest_at,
        });
        let tl_capped = Timeline::build(now, &seats, &[((None, 1), &capped_feed)], 30);
        assert_eq!(tl_capped.memory_from, Some(oldest_at));
    }

    #[test]
    fn a_lane_at_rest_keeps_its_state_and_outside_or_unreachable_seats_have_no_lane() {
        let now = base_time();
        let mut outside_seat = seat(2, "Writer", "codex", Pill::Running, 60, None);
        outside_seat.outside = true;

        let unreachable_seat = Seat {
            key: (Some("gpu-box".into()), UNREACHABLE),
            name: "gpu-box".into(),
            mark: "claude".into(),
            seat: None,
            place: None,
            state: Pill::Idle,
            for_secs: 0,
            task: None,
            model: None,
            outside: false,
        };

        // An agent that ended its turn well has a lane that is `Done`, and one that has said nothing has a lane that is `Idle`: S3-6, a
        // finished agent used to be folded into `Idle` here and was `Done` in every other list.
        let done_seat = seat(4, "Ops", "opencode", Pill::Done, 300, None);

        let tl = Timeline::build(now, &[outside_seat, unreachable_seat, done_seat], &[], 30);
        assert_eq!(tl.lanes.len(), 1);
        assert_eq!(tl.lanes[0].name, "Ops");
        assert_eq!(tl.lanes[0].state, Pill::Done);
        assert!(tl.lanes[0].runs.is_empty());
        let said_nothing = Timeline::build(now, &[seat(5, "Pi", "pi", Pill::Idle, 300, None)], &[], 30);
        assert_eq!(said_nothing.lanes[0].state, Pill::Idle, "no turn behind it: not done");
    }

    #[test]
    fn an_unnamed_lane_says_its_task_or_its_folder_under_its_name_and_a_named_lane_says_what_it_is() {
        let table = [
            ("unnamed, with a question", "Codex", "Codex", Some("Needs you: Drop the legacy table?"), Some("alpha"), "Needs you: Drop the legacy table?"),
            ("unnamed, with what failed", "Codex", "Codex", Some("Failed: cargo test: 2 failed"), None, "Failed: cargo test: 2 failed"),
            ("unnamed, with what it does", "Claude Code", "Claude Code", Some("Refactoring the parser"), Some("beta"), "Refactoring the parser"),
            ("unnamed, blanks and case do not tell a name from its product", "  codex ", "Codex", Some("Run rm -rf build/ ?"), None, "Run rm -rf build/ ?"),
            ("unnamed, no task: the folder", "Codex", "Codex", None, Some("alpha"), "alpha"),
            ("unnamed, a task of blanks is none: the folder", "Codex", "Codex", Some("  "), Some("alpha"), "alpha"),
            ("unnamed, no task and no folder: what it is", "Codex", "Codex", None, None, "Codex"),
            ("unnamed, a folder of blanks is none: what it is", "Codex", "Codex", None, Some(" "), "Codex"),
            ("named, with a task: still what it is", "Fix login", "Codex", Some("Needs you: Drop the legacy table?"), Some("alpha"), "Codex"),
            ("named, nothing else: what it is", "Review", "Claude Code", None, None, "Claude Code"),
        ];
        for (what, name, product, task, folder, second) in table {
            assert_eq!(lane_second_line(name, product, task, folder), second, "{what}");
        }
        // Two lanes that nobody named are told apart by what each is at, which is what S7 of the audit could not do.
        let one = lane_second_line("Codex", "Codex", Some("Needs you: Drop the legacy table?"), Some("alpha"));
        let two = lane_second_line("Codex", "Codex", Some("Needs you: Run rm -rf build/ ?"), Some("alpha"));
        assert_ne!(one, two);
    }

    #[test]
    fn a_lane_whose_last_run_failed_says_failed_and_not_idle_until_the_agent_runs_again() {
        let now = base_time();
        let lane_after = |state: Pill| Timeline::build(now, &[seat(4, "Ops", "opencode", state, 90, None)], &[], 30).lanes.remove(0).state;
        // What went wrong is not folded into the grey word of a lane at rest, whether or not the person has looked: the seat's own state
        // is how the agent ended and the window does not soften it.
        assert_eq!(lane_after(Pill::Failed), Pill::Failed);
        // S3-6: what ended well is `Done` and rests; what has said nothing is `Idle`. They are two states, not one.
        assert_eq!(lane_after(Pill::Done), Pill::Done, "what ended well rests, as Done");
        assert_eq!(lane_after(Pill::Idle), Pill::Idle);
        // The next run starts: the lane is a live one again and the failure is no longer what it says.
        assert_eq!(lane_after(Pill::Running), Pill::Running);
        assert_eq!(lane_after(Pill::Needs), Pill::Needs);
        // A failed lane has no run going on and is no worker: nothing is counted for the header of the Timeline.
        let failed = Timeline::build(now, &[seat(4, "Ops", "opencode", Pill::Failed, 90, None)], &[], 30);
        assert_eq!((failed.counts.working, failed.counts.asking), (0, 0));
        assert!(failed.lanes[0].runs.is_empty());
        assert_eq!(failed.describe()[1], "timeline lane 1 Ops: failed");
    }

    #[test]
    fn lane_order_is_kept_as_the_window_gives_it() {
        let now = base_time();
        let order_a = vec![
            seat(4, "Ops", "opencode", Pill::Idle, 0, None),
            seat(3, "Reviewer", "cursor", Pill::Needs, 60, None),
            seat(1, "Researcher", "claude", Pill::Running, 120, None),
            seat(2, "Writer", "codex", Pill::Done, 30, None),
        ];
        let tl_a = Timeline::build(now, &order_a, &[], 30);
        let names_a: Vec<&str> = tl_a.lanes.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names_a, vec!["Ops", "Reviewer", "Researcher", "Writer"]);

        let order_b = vec![
            seat(1, "Researcher", "claude", Pill::Running, 120, None),
            seat(2, "Writer", "codex", Pill::Done, 30, None),
            seat(3, "Reviewer", "cursor", Pill::Needs, 60, None),
            seat(4, "Ops", "opencode", Pill::Idle, 0, None),
        ];
        let tl_b = Timeline::build(now, &order_b, &[], 30);
        let names_b: Vec<&str> = tl_b.lanes.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names_b, vec!["Researcher", "Writer", "Reviewer", "Ops"]);
    }

    #[test]
    fn same_input_twice_gives_the_same_output_and_sample_describes_clip() {
        let now = base_time();
        let first = Timeline::sample(now);
        let second = Timeline::sample(now);
        assert_eq!(first, second);
        assert_eq!(first.layout(540.0, PX_PER_MIN), second.layout(540.0, PX_PER_MIN));
        assert_eq!(first.describe(), second.describe());

        assert_eq!(
            first.describe(),
            vec![
                "timeline lanes: 4",
                "timeline lane 1 Researcher: done 9m, running 11m",
                "timeline lane 2 Writer: needs 2m, done 8m",
                "timeline lane 3 Reviewer: needs 2m",
                "timeline lane 4 Ops: failed",
                "timeline link: Researcher run 1 -> Writer run 1",
                "timeline link: Writer run 2 -> Reviewer run 1",
            ]
        );
    }

    #[test]
    fn each_run_records_when_its_state_began() {
        let now = base_time();
        let sample = Timeline::sample(now);
        let mins_ago = |m: u64| now.checked_sub(Duration::from_secs(m * 60));
        // Researcher: done run ended 20m ago; running run began 11m ago.
        assert_eq!(sample.lanes[0].runs[0].state_since, mins_ago(20));
        assert_eq!(sample.lanes[0].runs[1].state_since, mins_ago(11));
        // Writer: waiting stretch began 14m ago; done stretch ended 4m ago.
        assert_eq!(sample.lanes[1].runs[0].state_since, mins_ago(14));
        assert_eq!(sample.lanes[1].runs[1].state_since, mins_ago(4));
        // Reviewer: waiting stretch began 2m ago.
        assert_eq!(sample.lanes[2].runs[0].state_since, mins_ago(2));
        // Ops: failed stretch happened 7m ago.
        assert_eq!(sample.lanes[3].runs[0].state_since, mins_ago(7));
    }
}


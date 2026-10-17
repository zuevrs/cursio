//! The data model of the Agents Timeline: lanes, runs, hand-off links and horizontal layout.
//!
//! This module turns the window's agent seats and per-session manager feeds into a pure value (`Timeline`) without reading
//! the clock or importing `gpui` or `rail`. The caller passes `now` and the ordered `Seat` slice so that every calculation
//! is deterministic and testable in the headless build shape as well as the window.

#![allow(dead_code)]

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
}

impl Run {
    /// The start of the turn when the whole turn's duration is known, or `None` when the turn's start was not told.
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
    Said,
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
    let mut out: String = collapsed.chars().take(max_chars - 1).collect();
    out.push('…');
    out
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
                                });
                                runs.push(Run {
                                    began: Some(fin_began),
                                    ended: Some(ended),
                                    state: Pill::Done,
                                    title: summary,
                                    said,
                                    whole: false,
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
                        });
                        runs.push(Run {
                            began: Some(run_began),
                            ended: None,
                            state: Pill::Running,
                            title: live_title,
                            said: None,
                            whole: false,
                        });
                    } else {
                        runs.push(Run {
                            began: Some(run_began),
                            ended: None,
                            state: Pill::Running,
                            title: live_title,
                            said: None,
                            whole: true,
                        });
                    }
                    Pill::Running
                }
                Pill::Needs => {
                    counts.asking += 1;
                    let wait_began = now.checked_sub(Duration::from_secs(seat.for_secs)).unwrap_or(now);
                    let (title, said) = match pending_wait.take() {
                        Some((_, wait_title, wait_said)) => (wait_title, wait_said),
                        None => (live_title, None),
                    };
                    runs.push(Run {
                        began: Some(wait_began),
                        ended: None,
                        state: Pill::Needs,
                        title,
                        said,
                        whole: false,
                    });
                    Pill::Needs
                }
                Pill::Done | Pill::Failed | Pill::Idle => {
                    // A lane with no run going on now and a pane there is `Idle`.
                    Pill::Idle
                }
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
                                let mins = (secs + 30) / 60;
                                if mins > 0 {
                                    format!("{word} {mins}m")
                                } else {
                                    format!("{word} {secs}s")
                                }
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
                state: Pill::Idle,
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

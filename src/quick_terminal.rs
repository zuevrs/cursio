//! The Quick Terminal: ONE terminal in a panel that floats over whatever app is in front, brought and put away by a key of its own.
//!
//! This file is what needs no window: where the panel goes on a display (`frame_in`), which display (`choose_display`), how big a share may be, what is kept for each display
//! (`Kept`), and what a press of the key does (`press`). The window's side is `host` (the view that holds the terminal), the system's is `macos::prepare_quick_panel`, and the
//! shell's is `shell/quick_terminal.rs`. The key that shows the WHOLE window (`[hotkey]`, in its two styles) is another thing and is not touched here.

use crate::config::{QuickDisplay, QuickEdge, QuickTerminalConfig};
use crate::summon::Frame;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub mod host;

/// The least that the panel is across and down, in points, whatever share is asked for: a terminal narrower or lower than this is of no use. A display that is smaller than
/// this gets a panel as big as the display and no bigger (`frame_in`).
pub const LEAST: (f64, f64) = (480.0, 280.0);

/// A share is a percent of the free part of the display (what the menu bar and the Dock leave), and it is held between these two, whoever asked: the file, a setting or a drag.
pub const SHARE_LEAST: u32 = crate::config::QUICK_SHARE_LEAST;
pub const SHARE_MOST: u32 = crate::config::QUICK_SHARE_MOST;

/// How long after the panel came up it does not take the keyboard going elsewhere for the user turning away: the system moves the keyboard about while a window is coming
/// up, and the panel that put itself away in that time would never be seen.
pub const SETTLE: Duration = Duration::from_millis(300);

/// A share held to what a share may be.
pub fn clamp_share(share: u32) -> u32 {
    share.clamp(SHARE_LEAST, SHARE_MOST)
}

/// What the two shares (across, down) are before anyone has asked for others: in the middle of the display, half of it each way; against the top or the bottom, all the
/// width and a fifth of the height; against a side, a fifth of the width and all the height.
pub const fn starting_shares(edge: QuickEdge) -> (u32, u32) {
    match edge {
        QuickEdge::Off => (50, 50),
        QuickEdge::Top | QuickEdge::Bottom => (100, 20),
        QuickEdge::Left | QuickEdge::Right => (20, 100),
    }
}

/// The shares to lay the panel out with: the one that is asked for where it is asked for, the edge's own where it is not, each held between `SHARE_LEAST` and `SHARE_MOST`.
pub fn shares(edge: QuickEdge, across: Option<u32>, down: Option<u32>) -> (u32, u32) {
    let (first_across, first_down) = starting_shares(edge);
    (clamp_share(across.unwrap_or(first_across)), clamp_share(down.unwrap_or(first_down)))
}

/// Whether a rectangle is something a window can be given: numbers, and room.
pub(crate) fn usable(area: &Frame) -> bool {
    [area.x, area.y, area.w, area.h].iter().all(|number| number.is_finite()) && area.w >= 1.0 && area.h >= 1.0
}

/// Where the panel goes in `area`, the free part of a display (what the menu bar and the Dock leave), in the system's coordinates (y grows upwards): `across` and `down`
/// are the shares, held to what a share may be. Never smaller than `LEAST`, and never bigger than the display, which wins where the two disagree (a small display gets a
/// panel that fills it). With no edge it is in the middle; against an edge it touches that edge and is in the middle of the way along it. An `area` that is not a
/// rectangle (a display that went away, a number that is not one) is taken for the screen a test is told of (`panel::FALLBACK`), so that the panel is always somewhere.
pub fn frame_in(area: Frame, edge: QuickEdge, across: u32, down: u32) -> Frame {
    let area = if usable(&area) { area } else { crate::panel::FALLBACK.0 };
    let (across, down) = (f64::from(clamp_share(across)) / 100.0, f64::from(clamp_share(down)) / 100.0);
    let w = (area.w * across).max(LEAST.0).min(area.w).floor();
    let h = (area.h * down).max(LEAST.1).min(area.h).floor();
    let middle_x = area.x + ((area.w - w) / 2.0).floor();
    let middle_y = area.y + ((area.h - h) / 2.0).floor();
    let (x, y) = match edge {
        QuickEdge::Off => (middle_x, middle_y),
        QuickEdge::Top => (middle_x, area.y + area.h - h),
        QuickEdge::Bottom => (middle_x, area.y),
        QuickEdge::Left => (area.x, middle_y),
        QuickEdge::Right => (area.x + area.w - w, middle_y),
    };
    Frame { x, y, w, h }
}

/// One display, as the system says it.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// What the system calls it (`localizedName`).
    pub name: String,
    /// All of it, the menu bar and the Dock included, in the system's coordinates.
    pub whole: Frame,
    /// The part that windows may take.
    pub free: Frame,
}

impl Display {
    /// What it is called in what is kept for it: its name and its size, so that two displays of one make are two, and one that comes back with another size is a new one.
    pub fn key(&self) -> String {
        format!("{} {}x{}", self.name, self.whole.w.round() as i64, self.whole.h.round() as i64)
    }
}

/// Gives each display that another display of the same name and size is too a name of its own, as the system's own list of displays does (`Studio`, `Studio (2)`): the one that stands furthest to the left, then
/// the highest, keeps the name the system gave, so that what is kept for a lone display or for the first of two is kept still, and the others say their place among the like. `key` is a name and a size,
/// so two monitors of one make and size were one display and one's drag was the other's; where a display stands is not what it is, so a desk that is put the other way round gives each its own back
/// only by the order it is in. The list keeps its order (the one with the menu bar first). Only the displays that macOS lists are told apart (`displays`), so this is built there and in the tests.
#[cfg(any(target_os = "macos", test))]
pub fn distinguish(mut displays: Vec<Display>) -> Vec<Display> {
    let mut taken: std::collections::BTreeSet<String> = displays.iter().map(Display::key).collect();
    let keys: Vec<String> = displays.iter().map(Display::key).collect();
    for key in keys.iter().collect::<std::collections::BTreeSet<_>>() {
        let mut like: Vec<usize> = (0..displays.len()).filter(|at| keys[*at] == **key).collect();
        if like.len() < 2 {
            continue;
        }
        like.sort_by(|a, b| displays[*a].whole.x.total_cmp(&displays[*b].whole.x).then(displays[*a].whole.y.total_cmp(&displays[*b].whole.y)).then(a.cmp(b)));
        let mut place = 1;
        for at in like.into_iter().skip(1) {
            // The next number that no display of this desk has the key of already (a monitor that is itself called `Studio (2)` is not taken for the second of two `Studio`).
            let mut named = displays[at].clone();
            loop {
                place += 1;
                named.name = format!("{} ({place})", displays[at].name);
                if !taken.contains(&named.key()) {
                    break;
                }
            }
            taken.insert(named.key());
            displays[at] = named;
        }
    }
    displays
}

/// Whether the point is in the rectangle (its left and bottom edges are in, its right and top are not, so that two displays side by side never both hold a point).
fn holds(frame: &Frame, at: (f64, f64)) -> bool {
    at.0 >= frame.x && at.0 < frame.x + frame.w && at.1 >= frame.y && at.1 < frame.y + frame.h
}

/// How much of `a` lies in `b`, in square points (0 when they do not meet, or when a number is not one).
pub(crate) fn overlap(a: &Frame, b: &Frame) -> f64 {
    // `f64::min` and `f64::max` pass over a NaN and answer the other number, so a frame with one in it would be taken for one that spans the whole of the other display.
    if ![a.x, a.y, a.w, a.h, b.x, b.y, b.w, b.h].iter().all(|number| number.is_finite()) {
        return 0.0;
    }
    let across = (a.x + a.w).min(b.x + b.w) - a.x.max(b.x);
    let down = (a.y + a.h).min(b.y + b.h) - a.y.max(b.y);
    if across > 0.0 && down > 0.0 { across * down } else { 0.0 }
}

/// The display that the panel opens on. The first of `displays` is the one with the menu bar, which is where it opens when the way cannot be followed: the pointer is
/// somewhere none of them holds, the app in front has no window to look at, the window is on a display that is no longer there. `None` only when there is no display at all.
pub fn choose_display(displays: &[Display], way: QuickDisplay, pointer: Option<(f64, f64)>, window: Option<Frame>) -> Option<&Display> {
    let primary = displays.first()?;
    let found = match way {
        QuickDisplay::MenuBar => None,
        QuickDisplay::Mouse => pointer.and_then(|at| displays.iter().find(|display| holds(&display.whole, at))),
        // A window that lies on two displays is on the one that has most of it.
        QuickDisplay::Window => window.and_then(|window| {
            displays
                .iter()
                .map(|display| (overlap(&display.whole, &window), display))
                .filter(|(shared, _)| *shared > 0.0)
                .max_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, display)| display)
        }),
    };
    Some(found.unwrap_or(primary))
}

/// What a drag left for one display: the shares, and the edge they were left for (a share of the width against the top is of no use against a side).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Left {
    edge: QuickEdge,
    across: u32,
    down: u32,
}

/// What is kept for each display between one time and the next: the shares that a drag left, under the display's `key`. The file is `quick_terminal.json` in Cursio's own folder.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    displays: BTreeMap<String, Left>,
}

/// The name of the file that `Kept` is read from and written to, in the folder `config::data_dir` says.
pub const KEPT_FILE: &str = "quick_terminal.json";

impl Kept {
    /// Where it is kept.
    pub fn place() -> PathBuf {
        crate::config::data_dir().join(KEPT_FILE)
    }

    /// What a file holds. A file that is not there, or that cannot be read as this, is an empty one: nothing was lost that mattered, the shares are the settings' again.
    pub fn read(path: &Path) -> Kept {
        std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    /// Writes it whole or not at all (`atomic_file`), for the person alone, and without a wait for the disk: it is written where a drag ends, on the window's own thread, and the next drag
    /// writes it again.
    pub fn write(&self, path: &Path) -> std::io::Result<()> {
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        crate::atomic_file::write_quick(path, &bytes, crate::atomic_file::PRIVATE)
    }

    /// The shares left for this display against this edge, or none where nothing was left for that edge.
    pub fn shares_for(&self, display: &Display, edge: QuickEdge) -> Option<(u32, u32)> {
        self.displays.get(&display.key()).filter(|left| left.edge == edge).map(|left| (clamp_share(left.across), clamp_share(left.down)))
    }

    /// A drag ended with these shares on this display against this edge.
    pub fn keep(&mut self, display: &Display, edge: QuickEdge, across: u32, down: u32) {
        self.displays.insert(display.key(), Left { edge, across: clamp_share(across), down: clamp_share(down) });
    }

    /// Every display is given back to the settings: the person changed the edge or a percent, and what a drag left would hide the change.
    pub fn forget_all(&mut self) {
        self.displays.clear();
    }

    /// Whether nothing is kept for any display (what the tests look at: the window forgets by `forget_all` and never asks).
    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.displays.is_empty()
    }
}

/// The shares for `display` as the settings and what was kept say: the shares that a drag left for this edge on this display where there are some, else the settings' own
/// (`shares`).
pub fn shares_of(display: &Display, settings: &QuickTerminalConfig, kept: &Kept) -> (u32, u32) {
    kept.shares_for(display, settings.edge).unwrap_or_else(|| shares(settings.edge, settings.width, settings.height))
}

/// Where the panel goes on `display`: the free part of it, laid out by `shares_of`.
pub fn place_on(display: &Display, settings: &QuickTerminalConfig, kept: &Kept) -> Frame {
    let (across, down) = shares_of(display, settings, kept);
    frame_in(display.free, settings.edge, across, down)
}

/// A side of the panel that can be dragged to change how much of the display it takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grip {
    Top,
    Bottom,
    Left,
    Right,
}

/// The sides that can be dragged: against an edge, the one that faces away from it (the panel stays at its edge); in the middle, all four (it stays in the middle).
pub fn grips(edge: QuickEdge) -> &'static [Grip] {
    match edge {
        QuickEdge::Off => &[Grip::Top, Grip::Bottom, Grip::Left, Grip::Right],
        QuickEdge::Top => &[Grip::Bottom],
        QuickEdge::Bottom => &[Grip::Top],
        QuickEdge::Left => &[Grip::Right],
        QuickEdge::Right => &[Grip::Left],
    }
}

/// The shares that the pointer asks for by dragging `grip` in `area` (the free part of the display): across and down, each only where the grip changes it, in whole percents
/// held to `SHARE_LEAST` and `SHARE_MOST`. Against an edge the share is how far the pointer is from that edge; in the middle it is twice how far the pointer is from the middle of
/// the display, since the panel grows to both sides. A side that cannot be dragged, a pointer that is not a point and an area that is not a rectangle ask for nothing.
pub fn dragged(edge: QuickEdge, grip: Grip, area: Frame, pointer: (f64, f64)) -> (Option<u32>, Option<u32>) {
    if !grips(edge).contains(&grip) || !usable(&area) || !pointer.0.is_finite() || !pointer.1.is_finite() {
        return (None, None);
    }
    let percent = |part: f64, whole: f64| clamp_share((part / whole * 100.0).round().max(0.0).min(f64::from(u32::MAX)) as u32);
    let (middle_x, middle_y) = (area.x + area.w / 2.0, area.y + area.h / 2.0);
    match (edge, grip) {
        (QuickEdge::Off, Grip::Left | Grip::Right) => (Some(percent(2.0 * (pointer.0 - middle_x).abs(), area.w)), None),
        (QuickEdge::Off, Grip::Top | Grip::Bottom) => (None, Some(percent(2.0 * (pointer.1 - middle_y).abs(), area.h))),
        (QuickEdge::Top, _) => (None, Some(percent(area.y + area.h - pointer.1, area.h))),
        (QuickEdge::Bottom, _) => (None, Some(percent(pointer.1 - area.y, area.h))),
        (QuickEdge::Left, _) => (Some(percent(pointer.0 - area.x, area.w)), None),
        (QuickEdge::Right, _) => (Some(percent(area.x + area.w - pointer.0, area.w)), None),
    }
}

/// What a press of the key, or the palette's line, does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// The panel comes up, with the keyboard.
    Show,
    /// The panel goes away at once; its shell lives on.
    Hide,
    /// The panel is up and something else has the keyboard (it stays on top when it is not to hide): it takes the keyboard.
    Focus,
    /// Nothing: a window of Cursio is being summoned, and two things coming up at once are in each other's way.
    Wait,
}

/// What the press does: `shown` is whether the panel is on the screen, `has_keyboard` whether it has the keyboard, `window_coming` whether Cursio's own window is being
/// summoned just now (a slide is under way, or it was brought a moment ago).
pub fn press(shown: bool, has_keyboard: bool, window_coming: bool) -> Press {
    match (shown, has_keyboard) {
        (true, true) => Press::Hide,
        (true, false) => Press::Focus,
        (false, _) if window_coming => Press::Wait,
        (false, _) => Press::Show,
    }
}

/// Whether the panel goes away because the keyboard went elsewhere: when the setting says so, the panel does not have it, and it has been up for longer than `SETTLE`.
pub fn leaves_with_the_keyboard(hide_on_blur: bool, has_keyboard: bool, up_for: Duration) -> bool {
    hide_on_blur && !has_keyboard && up_for > SETTLE
}

/// The displays of this system, the one with the menu bar first. Where the system cannot say (a scripted run, a system that has no panel yet), it is the one screen that every
/// picture is told of (`panel::FALLBACK`), so that the panel is always somewhere.
pub fn displays(scripted: bool) -> Vec<Display> {
    #[cfg(target_os = "macos")]
    if !scripted {
        let found = crate::macos::displays();
        if !found.is_empty() {
            return distinguish(found);
        }
    }
    #[cfg(not(target_os = "macos"))]
    let _ = scripted;
    vec![Display { name: String::new(), whole: Frame { x: 0.0, y: 0.0, w: 1440.0, h: 900.0 }, free: crate::panel::FALLBACK.0 }]
}

/// Where the display with the menu bar ends at the top: what a window's place is counted from (`panel::options`).
pub fn ceiling(displays: &[Display]) -> f64 {
    displays.first().map_or(crate::panel::FALLBACK.1, |first| first.whole.y + first.whole.h)
}

/// The glass behind a panel of this size, measured from the window's top left like every shape: the whole window, rounded at `radius`. A shape has one radius, so where the panel
/// sits on an edge the shape is carried past the window by one radius on that side, and the window cuts the corners off there: square against the edge, round everywhere else.
pub fn glass_shape(w: f64, h: f64, edge: QuickEdge, radius: f64) -> crate::panel::Shape {
    let (mut x, mut y, mut across, mut down) = (0.0, 0.0, w, h);
    match edge {
        QuickEdge::Off => {}
        QuickEdge::Top => {
            y = -radius;
            down += radius;
        }
        QuickEdge::Bottom => down += radius,
        QuickEdge::Left => {
            x = -radius;
            across += radius;
        }
        QuickEdge::Right => across += radius,
    }
    crate::panel::Shape { x, y, w: across, h: down, radius }
}

/// What the panel's key is, as the config says it: none when it is empty. The same reading as the other keys that work from any app (`quick_entry::wanted_key`).
#[cfg(any(not(windows), test))]
pub fn wanted_key(config: &QuickTerminalConfig) -> crate::quick_entry::WantedKey {
    crate::quick_entry::wanted_key(&config.key)
}

/// What the menu and the settings say when the system does not give the key (`error` is what it answered), and when the file writes it as something that is not a key: a line, as
/// the lines of the other shortcuts are.
#[cfg(any(not(windows), test))]
pub fn key_problem(key: &crate::quick_entry::WantedKey, error: &str) -> Option<String> {
    use crate::quick_entry::WantedKey;
    match key {
        WantedKey::None => None,
        WantedKey::Key(key) => Some(tr_f!("Quick terminal: {} is not available: {error}", key.describe(), error = error)),
        WantedKey::Invalid(why) => Some(tr_f!("Quick terminal: the shortcut in the settings is not valid: {why}", why = why)),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod distinct_tests;

//! The stops of the track: which levels an agent's `Effort` gets a card for, in the agent's own order, and which stop is its own default.
//!
//! Only what is in the agent's own list is drawn: a level is never made up, renamed or put in another order here, except that a list which the agent gives from the most to the least
//! (Grok's `Extra High` to `Low`) is the same scale read from its other end. A control gets a card
//! when it has three to eight levels that go from less to more by the words every agent uses (`low` before `high`), as the track says
//! `Faster` at its left end and `Smarter` at its right one; anything else (two levels, more than eight, words that have no order) keeps
//! the rows of the list, which are also the way a screen reader and a script reach every level. The rule is the old slider's
//! (`git log --diff-filter=D -- src/chat_ui/level_slider.rs`), which the owner's calm pill had, with two changes of `build86_effort_like_the_video`
//! (e2): the top may be a word that no table knows yet, and the most is eight and no longer six (Codex's own list is `Low` to `Ultra`, six words with
//! `Max` and `Ultra` over `Xhigh`, and `rank_of` had no place for `Ultra`, so the card was never drawn for it).

use crate::chat_options::{self, LevelRow, ModelControl};

/// The most stops a track has: the eight words `none, minimal, low, medium, high, xhigh, max, ultra` are the longest list that the agents' words make, and
/// eight stops stand 32.9 points apart on the 230 points that the card's track has between its first stop and its last (`paint::CARD_W` less its two
/// pads, the line and the handle's radius and air at both ends), which is more than the 28 that build86's brief asked to keep and the 24 that a finger
/// needs (`controls::HIT`); with more levels the stops would be closer than that.
pub const MOST_STOPS: usize = 8;
/// The fewest: two levels are a switch, not a track.
pub const LEAST_STOPS: usize = 3;

/// What a level is called with the agent's letters and spaces taken out: `Extra High`, `extra-high` and `xhigh` are compared in words.
fn letters(text: &str) -> String {
    text.chars().filter(|ch| ch.is_alphanumeric()).collect::<String>().to_lowercase()
}

/// How far up the scale a level is, from what the agents call theirs, or none where the words say no place on it (the agent's own default,
/// a name that nobody has used). A rank is only compared with the ranks of the same list: nothing is said of what the words mean to the
/// model, only that `low` comes before `high`.
fn rank_of(level: &LevelRow) -> Option<u8> {
    [&level.value, &level.label].into_iter().find_map(|word| match letters(word).as_str() {
        "off" | "none" | "no" | "false" | "disabled" => Some(0),
        "minimal" | "min" | "minimum" | "lowest" => Some(1),
        "low" => Some(2),
        "medium" | "med" | "mid" | "moderate" => Some(3),
        "high" => Some(4),
        "xhigh" | "extrahigh" | "veryhigh" => Some(5),
        "max" | "maximum" | "highest" => Some(6),
        "ultra" => Some(7),
        _ => None,
    })
}

/// Whether a level is the agent's own choice and not a point of the scale: `Default`, `Provider default` and `Auto`. It has no rank, and
/// its stop is the one that the card calls `Recommended`.
pub fn is_own_choice(level: &LevelRow) -> bool {
    chat_options::is_usual(&level.label) || level.label.eq_ignore_ascii_case("auto")
}

/// How many known levels must rise before a word that no table knows for the track to be drawn with that word as its top: an agent's newest, highest
/// level has a name nobody has used yet (the next model's `Ultra`), and three known ones before it say that it is the top of a scale.
pub const KNOWN_BEFORE_A_NEW_TOP: usize = 3;

/// Whether the levels go from less to more in the order that the agent lists them: every one that is not its own choice has a rank, and
/// the ranks rise. At least two have one, or there is no scale to put a track along. The ONE word that may have no rank is the last level of the
/// list (a name for the top that nobody has used yet), and only when at least `KNOWN_BEFORE_A_NEW_TOP` known levels rise before it; it is drawn as
/// the agent gives it and is never renamed or guessed.
fn in_order(levels: &[LevelRow]) -> bool {
    let (mut before, mut ranked) = (None, 0);
    for (at, level) in levels.iter().enumerate().filter(|(_, level)| !is_own_choice(level)) {
        let Some(rank) = rank_of(level) else { return at + 1 == levels.len() && ranked >= KNOWN_BEFORE_A_NEW_TOP };
        if before.is_some_and(|before| rank <= before) {
            return false;
        }
        (before, ranked) = (Some(rank), ranked + 1);
    }
    ranked >= 2
}

/// One stop of the track: a level as the agent words it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stop {
    pub value: String,
    pub label: String,
    /// What the agent says of this level, where it says something (Codex's "Balances speed and reasoning depth for everyday tasks").
    pub tip: Option<String>,
    /// Whether it is the agent's own choice (`Default`, `Provider default`, `Auto`).
    pub own: bool,
}

impl Stop {
    /// Whether this level is the one that turns thinking off (`Off`, `None`): the scale's lowest rank, which the bars of the chip (`bars`) leave unlit.
    pub fn is_off(&self) -> bool {
        rank_of(&LevelRow { value: self.value.clone(), label: self.label.clone(), tip: None, current: false }) == Some(0)
    }
}

/// The stops of one agent's track, and where it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stops {
    /// The id of the setting that a level is asked of the agent by.
    pub id: String,
    pub stops: Vec<Stop>,
    /// The stop that the agent is at.
    pub current: usize,
    /// The stop that is `Recommended`: the level that the agent recommends where it says one (AIR `recommendedValue`), else the agent's own default, where its list has one. An agent
    /// that names none shows none.
    pub default: Option<usize>,
    /// The stop that turns thinking off (`Stop::is_off`), where the list has one: the one stop where the track has no cells and nothing moves.
    pub off: Option<usize>,
}

impl Stops {
    /// The track of this control, or none where its levels keep the rows of the list (see the top of this file).
    pub fn of(control: &ModelControl) -> Option<Stops> {
        // A setting with no id cannot be asked for.
        let id = control.levels_id.clone()?;
        // An agent that lists its levels from the most to the least (Grok: `Extra High`, `High`, `Medium`, `Low`) has the same scale: the track reads it from the other end, the least at
        // its left, each level as the agent words it (his A1062: Grok's menu kept the row `Effort` and a plain list where every other agent has the track).
        let mut levels = control.levels.clone();
        if !in_order(&levels) {
            levels.reverse();
        }
        // A list with no level lit has no place to put the handle.
        let current = levels.iter().position(|level| level.current)?;
        if !(LEAST_STOPS..=MOST_STOPS).contains(&levels.len()) || !in_order(&levels) {
            return None;
        }
        let stops: Vec<Stop> = levels
            .iter()
            .map(|level| Stop { value: level.value.clone(), label: level.label.clone(), tip: level.tip.clone(), own: is_own_choice(level) })
            .collect();
        // The stop that is `Recommended`: the level that the agent itself recommends (`ModelControl::recommended`) where it says one, else its own choice, where its list has one.
        let said = control.recommended.iter().find(|(setting, _)| *setting == id).and_then(|(_, value)| stops.iter().position(|stop| stop.value == *value));
        let default = said.or_else(|| stops.iter().position(|stop| stop.own));
        let off = stops.iter().position(Stop::is_off);
        Some(Stops { id, stops, current, default, off })
    }

    /// How many stops there are.
    pub fn len(&self) -> usize {
        self.stops.len()
    }

    /// The last stop, the agent's top level.
    pub fn top(&self) -> usize {
        self.stops.len() - 1
    }

    /// What makes this list of levels the one it is: the setting's id and the words of its levels in order, and not the level that is current. A card keeps what it knows of a
    /// list (where the handle was, its glide, the name that was drawn) only while this stays the same.
    pub fn signature(&self) -> String {
        let mut said = self.id.clone();
        for stop in &self.stops {
            said.push('\u{1f}');
            said.push_str(&stop.value);
        }
        said
    }

    /// Where stop `index` stands along the way from the first stop to the last, 0 to 1.
    pub fn place(&self, index: usize) -> f32 {
        index as f32 / self.top() as f32
    }

    /// The stop one step from `index` towards more (`+1`) or less (`-1`), or the same one at an end of the track.
    pub fn step(&self, index: usize, by: isize) -> usize {
        (index as isize + by).clamp(0, self.top() as isize) as usize
    }

    /// How much the agent works at stop `index`, 0 to 1, over the range this list really has: nothing at the stop that turns thinking off, and for the stops that are on
    /// an even step each by their order, so that the first of five is a fifth and the last is all of it, as the first of three is a third. The first `Low` or `Minimal` is on
    /// (it is the first step, not the floor), and so are `Auto`, `Default` and `Provider default`: only `Stop::is_off` says a stop is off, never its place or its word.
    pub fn strength(&self, index: usize) -> f32 {
        if self.off == Some(index) {
            return 0.0;
        }
        let behind_off = usize::from(self.off.is_some_and(|off| off < index));
        let on = self.stops.len() - usize::from(self.off.is_some());
        (index.min(self.top()) - behind_off + 1) as f32 / on as f32
    }

    /// The same for a handle at `place` (0 to 1 along the track): straight between the strengths of the two stops it is between, so that a handle that glides or is dragged
    /// changes the strength smoothly, and one that rests on a stop has the strength of that stop.
    pub fn strength_at(&self, place: f32) -> f32 {
        let at = place.clamp(0.0, 1.0) * self.top() as f32;
        let (low, along) = (at.floor() as usize, at.fract());
        let high = (low + 1).min(self.top());
        let from = self.strength(low);
        from + (self.strength(high) - from) * along
    }

    /// How much of the cells there is with the handle at `place`: none on the stop that turns thinking off, all of it from the next stop on, and in between by how far the
    /// handle is from the off stop, so that cells come in and go out as the handle leaves and comes to it and never switch. A list with no off stop has all of it everywhere.
    pub fn presence_at(&self, place: f32) -> f32 {
        let Some(off) = self.off else { return 1.0 };
        let at = place.clamp(0.0, 1.0) * self.top() as f32;
        (at - off as f32).abs().min(1.0)
    }
}

/// Whether the model control of an agent gets a card for its levels.
pub fn takes_a_card(control: &ModelControl) -> bool {
    Stops::of(control).is_some()
}

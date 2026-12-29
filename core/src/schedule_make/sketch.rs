//! A first draft of an Automation from the words of one message of a Thread. The words are read as UNTRUSTED text: a message may be pasted from anywhere, and an agent's own answer may carry what a page told
//! it. So little is taken from them, and each thing that is taken is one that a person sees in the form and may change before anything is saved:
//!
//! - The prompt is the message itself, made plain (`program_status::shown`: what shows nothing is left out, a control character and a line break are a space), and the draft says when that changed anything.
//! - The time is the one rhythm and the one time of day that the message says in the plain forms below, and nothing where it says two, or says one in another way: the form asks for it then. What comes out is always
//!   `every Nm`, `every Nh`, `daily`, `weekdays` or `weekly` with a time of day, so no event, no cron line and no moment is ever made from words.
//! - The clock is the zone that the message names where the reader of the config knows it; where it names one that cannot be read (`EST` is a zone of two continents) the form asks.
//! - Everything else is what the Thread is (`Origin`: its folder, the program of its agent, the Computer it runs on). The window says it and the words never do: a message that names another folder, another
//!   agent, a command or a flag sets none of them, and nothing here can make a command to run.

use crate::config::MOST_SCHEDULE_NAME;
use crate::schedule::Spec;
use crate::zone::Zone;

/// The shortest interval that words may set by themselves, in minutes: an agent that starts every few minutes is a cost that a person chooses.
const SHORTEST_EVERY: u32 = 15;
/// The longest, a day: longer than that is `daily` or `weekly`.
const LONGEST_EVERY: u32 = 24 * 60;

/// The areas that the database of zones names its places by: a word with a slash in it is a zone only when it begins with one of these (`src/main.rs` and `Docs/Notes` are not).
const AREAS: &[&str] = &["Africa", "America", "Antarctica", "Arctic", "Asia", "Atlantic", "Australia", "Europe", "Indian", "Pacific"];

/// Names of zones that more than one place has, or that a person means loosely (`CST` is a zone of three countries): words in capitals that are one of these ask for a zone, and none is guessed.
const LOOSE_ZONES: &[&str] = &[
    "EST", "EDT", "CST", "CDT", "MST", "MDT", "PST", "PDT", "AKST", "AKDT", "HST", "AST", "ADT", "NST", "NDT", "CET", "CEST", "EET", "EEST", "WET", "WEST", "BST", "IST", "MSK", "JST", "KST", "SGT", "HKT", "AEST",
    "AEDT", "ACST", "ACDT", "AWST", "NZST", "NZDT", "SAST", "EAT", "WAT", "PKT", "PHT",
];

/// The days of the week, Monday first: the word that the schedule language writes, then the words that name it (the whole name first).
const DAYS: [(&str, &[&str]); 7] = [
    ("mon", &["monday", "mon"]),
    ("tue", &["tuesday", "tue", "tues"]),
    ("wed", &["wednesday", "wed"]),
    ("thu", &["thursday", "thu", "thur", "thurs"]),
    ("fri", &["friday", "fri"]),
    ("sat", &["saturday", "sat"]),
    ("sun", &["sunday", "sun"]),
];

/// Words that tell when and how often, and so tell nothing of what an Automation is called.
const NOT_A_NAME: &[&str] = &[
    "every", "each", "day", "days", "daily", "everyday", "weekday", "weekdays", "workday", "workdays", "hourly", "at", "on", "in", "the", "a", "an", "and", "or", "to", "through", "please", "my", "me", "for",
    "from", "of", "then", "am", "pm", "noon", "midnight", "utc", "gmt", "minute", "minutes", "min", "mins", "hour", "hours", "hr", "hrs", "time", "zone", "timezone", "tz",
];

/// What the Thread is that the message is in: where an Automation made from it would run, and with which agent. The window says these, and the words of the message are never read for them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Origin {
    /// The Thread's folder as the form says a folder (`~/app`).
    pub folder: Option<String>,
    /// The program that starts the Thread's agent, as its card says it (`claude`): none where no card names it, and the form then asks for an agent.
    pub agent: Option<String>,
    /// The Computer the Thread runs on: none for this one.
    pub computer: Option<String>,
}

/// The clock that the times of the draft are on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Clock {
    /// This computer's, which is what an Automation has unless it names a zone.
    Local,
    /// A zone that the message names and the reader of the config knows, as it was written (`Europe/Berlin`, `UTC`).
    Named(String),
    /// Words of the message that name a zone and cannot be read as one, cut short for the line that asks; none is chosen.
    Unclear(String),
}

/// What a message comes to as an Automation: a first draft, to be read and changed by the person before it is saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sketch {
    /// A name made from the first words that are not about the time (`summarize-open-prs`), as the form likes a name: letters, digits and hyphens, at most as long as a name may be.
    pub name: String,
    /// What the agent would be asked: the message, made plain.
    pub prompt: String,
    /// Whether making the message plain changed it beyond trimming its ends: a line break or a run of blanks is one space, and what shows nothing or is a control character is gone.
    pub altered: bool,
    /// The time in the language of the schedules, where the message says exactly one that this reads; none where it says none, says more than one, or says it another way.
    pub when: Option<String>,
    /// Whether the message says something of when that did not make a time: a rhythm with no time of day, a time of day with no rhythm, more than one of either, or one that cannot be read. `when` is none then,
    /// as it is where nothing is said of when; the form that changes an Automation tells the person the first and says nothing of the second.
    pub when_unread: bool,
    pub clock: Clock,
    pub origin: Origin,
}

impl Sketch {
    /// Whether the time is still to be asked of the person.
    pub fn asks_time(&self) -> bool {
        self.when.is_none()
    }

    /// Whether the clock is still to be asked of the person (the tests ask it; the form reads `clock`).
    #[cfg(any(test, test_support))]
    pub fn asks_clock(&self) -> bool {
        matches!(self.clock, Clock::Unclear(_))
    }
}

/// The draft that `message` makes in the Thread that is `origin`.
pub fn of(message: &str, origin: Origin) -> Sketch {
    let prompt = crate::program_status::shown(message, usize::MAX);
    let words = words(message);
    let (rhythm, time) = (rhythm_of(&words), time_of(&words));
    let said_when = !matches!(rhythm, Said::Nothing) || !matches!(time, Said::Nothing);
    let when = when_of(rhythm, time);
    Sketch {
        name: name_of(&words),
        altered: prompt != message.trim(),
        prompt,
        when_unread: said_when && when.is_none(),
        when,
        clock: clock_of(&words),
        origin,
    }
}

/// One word of the message: as it was said, and in lower case, with the marks round it taken off.
struct Word {
    said: String,
    low: String,
}

fn words(text: &str) -> Vec<Word> {
    let marks = |ch: char| matches!(ch, '.' | ',' | ';' | ':' | '!' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '"' | '\'' | '`' | '\u{201c}' | '\u{201d}' | '\u{2018}' | '\u{2019}' | '*' | '_' | '<' | '>');
    text.split_whitespace()
        .filter_map(|raw| {
            let said = raw.trim_matches(marks);
            if said.is_empty() {
                return None;
            }
            // `a.m.` and `p.m.` are `am` and `pm`.
            let low = match said.to_lowercase().as_str() {
                "a.m" => "am".to_string(),
                "p.m" => "pm".to_string(),
                other => other.to_string(),
            };
            Some(Word { said: said.to_string(), low })
        })
        .collect()
}

/// What the words say of one kind of thing: nothing, exactly one, or something that cannot be told apart (more than one, or one that cannot be read).
#[derive(Debug, PartialEq)]
enum Said<T> {
    Nothing,
    One(T),
    Unclear,
}

impl<T: PartialEq> Said<T> {
    /// Another thing of this kind was said: the same again changes nothing, another one makes it unclear.
    fn add(&mut self, found: T) {
        *self = match std::mem::replace(self, Said::Nothing) {
            Said::Nothing => Said::One(found),
            Said::One(held) if held == found => Said::One(held),
            _ => Said::Unclear,
        };
    }

    /// Something of this kind was said that cannot be read.
    fn blur(&mut self) {
        *self = Said::Unclear;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Rhythm {
    Daily,
    Weekdays,
    /// Days of the week, Monday the lowest bit.
    Weekly(u8),
    /// Every so many minutes.
    Every(u32),
}

/// The day of the week that `word` names, from 0 for Monday. `plural` reads `mondays`, which is every Monday.
fn day_of(word: &str, plural: bool) -> Option<usize> {
    if plural {
        let whole = word.strip_suffix('s')?;
        DAYS.iter().position(|(_, names)| names[0] == whole)
    } else {
        DAYS.iter().position(|(_, names)| names.contains(&word))
    }
}

/// The day after `every`, as a name or a plural.
fn day_after_every(word: &str) -> Option<usize> {
    day_of(word, false).or_else(|| day_of(word, true))
}

/// What follows the word `every` (at `at`): how many words after it were used, and the rhythm, or none where what follows cannot be read (`every morning`, `every 3rd day`, `every minute`).
fn every(words: &[Word], at: usize) -> (usize, Option<Rhythm>) {
    let low = |n: usize| words.get(at + n).map_or("", |word| word.low.as_str());
    let first = low(1);
    match first {
        // `every morning` says how often and not at what time: the time of day is said by the words that give one.
        "day" | "morning" | "afternoon" | "evening" | "night" => return (1, Some(Rhythm::Daily)),
        "weekday" | "workday" => return (1, Some(Rhythm::Weekdays)),
        "hour" => return (1, Some(Rhythm::Every(60))),
        _ => {}
    }
    if let Some(day) = day_after_every(first) {
        // A list of days: `every monday and thursday`, `every mon, thu`.
        let (mut mask, mut used) = (1_u8 << day, 1);
        loop {
            let (step, next) = if matches!(low(used + 1), "and" | "&" | "or") { (2, low(used + 2)) } else { (1, low(used + 1)) };
            match day_after_every(next) {
                Some(day) => {
                    mask |= 1 << day;
                    used += step;
                }
                None => break,
            }
        }
        return (used, Some(Rhythm::Weekly(mask)));
    }
    let digits = first.chars().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return (0, None);
    }
    let count: Option<u32> = first[..digits].parse().ok();
    // The unit is glued to the number (`30m`) or the next word (`30 minutes`).
    let (unit, used) = if digits < first.len() { (&first[digits..], 1) } else { (low(2), 2) };
    let rhythm = match (count, unit) {
        (Some(count), "minute" | "minutes" | "min" | "mins" | "m") => Some(Rhythm::Every(count)),
        (Some(count), "hour" | "hours" | "hr" | "hrs" | "h") => count.checked_mul(60).map(Rhythm::Every),
        (Some(1), "day" | "days") => Some(Rhythm::Daily),
        _ => None,
    };
    (used, rhythm)
}

/// The one rhythm that the words say.
fn rhythm_of(words: &[Word]) -> Said<Rhythm> {
    let mut said = Said::Nothing;
    let mut at = 0;
    while at < words.len() {
        let here = words[at].low.as_str();
        let low = |n: usize| words.get(at + n).map_or("", |word| word.low.as_str());
        match here {
            "daily" | "everyday" => said.add(Rhythm::Daily),
            "weekdays" | "workdays" | "mon-fri" => said.add(Rhythm::Weekdays),
            "hourly" => said.add(Rhythm::Every(60)),
            "monday" if matches!(low(1), "to" | "through" | "-") && low(2) == "friday" => {
                said.add(Rhythm::Weekdays);
                at += 2;
            }
            "every" | "each" => match every(words, at) {
                (used, Some(rhythm)) => {
                    said.add(rhythm);
                    at += used;
                }
                (used, None) => {
                    said.blur();
                    at += used;
                }
            },
            // `mondays` is every Monday; a lone `monday` may be one of them or only the next, so it says nothing.
            other => {
                if let Some(day) = day_of(other, true) {
                    said.add(Rhythm::Weekly(1 << day));
                }
            }
        }
        at += 1;
    }
    said
}

/// A time of day in one word, with the word after it for `9 pm`: none where the word is no clock, `Some(None)` where it looks like one and cannot be read (`9:00`, which is morning to some and evening to
/// others, `25:00`, `13pm`), and the hour and the minute where it is one. A bare number is no clock; a time with no `am` or `pm` is read only in the form of the 24 hour clock, `09:00`.
fn clock_of_word(word: &str, next: Option<&str>) -> Option<Option<(u32, u32)>> {
    let letters = word.find(|ch: char| ch.is_alphabetic());
    let (digits, suffix) = match letters {
        Some(at) => (&word[..at], &word[at..]),
        None => (word, next.filter(|next| matches!(*next, "am" | "pm")).unwrap_or("")),
    };
    let (hour, minute) = match digits.split_once(':') {
        Some((hour, minute)) => (hour, Some(minute)),
        None => (digits, None),
    };
    let numbers = |text: &str, width: std::ops::RangeInclusive<usize>| width.contains(&text.len()) && text.chars().all(|ch| ch.is_ascii_digit());
    if !numbers(hour, 1..=2) || minute.is_some_and(|minute| !numbers(minute, 2..=2)) {
        return None;
    }
    let (hour_number, minute_number): (u32, u32) = (hour.parse().ok()?, minute.map_or(Some(0), |minute| minute.parse().ok())?);
    match suffix {
        "am" | "pm" => {
            let read = (1..=12).contains(&hour_number) && minute_number < 60;
            Some(read.then(|| (hour_number % 12 + if suffix == "pm" { 12 } else { 0 }, minute_number)))
        }
        "" if minute.is_some() => {
            let read = hour.len() == 2 && hour_number < 24 && minute_number < 60;
            Some(read.then_some((hour_number, minute_number)))
        }
        _ => None,
    }
}

/// The one time of day that the words say.
fn time_of(words: &[Word]) -> Said<(u32, u32)> {
    let mut said = Said::Nothing;
    for (at, word) in words.iter().enumerate() {
        match word.low.as_str() {
            "noon" => said.add((12, 0)),
            "midnight" => said.add((0, 0)),
            low => match clock_of_word(low, words.get(at + 1).map(|next| next.low.as_str())) {
                None => {}
                Some(Some(time)) => said.add(time),
                Some(None) => said.blur(),
            },
        }
    }
    said
}

/// The days of a mask as the schedule language writes them (`mon,thu`).
fn day_words(mask: u8) -> String {
    DAYS.iter().enumerate().filter(|(day, _)| mask & (1 << day) != 0).map(|(_, (word, _))| *word).collect::<Vec<_>>().join(",")
}

/// The time in the schedule language, where the words said one rhythm and what goes with it, and the reader of the schedules keeps it as a time on the clock.
fn when_of(rhythm: Said<Rhythm>, time: Said<(u32, u32)>) -> Option<String> {
    let at = |(hour, minute): (u32, u32)| format!("{hour:02}:{minute:02}");
    let when = match (rhythm, time) {
        (Said::One(Rhythm::Every(minutes)), Said::Nothing) if (SHORTEST_EVERY..=LONGEST_EVERY).contains(&minutes) => {
            if minutes % 60 == 0 { format!("every {}h", minutes / 60) } else { format!("every {minutes}m") }
        }
        (Said::One(Rhythm::Daily), Said::One(time)) => format!("daily {}", at(time)),
        (Said::One(Rhythm::Weekdays), Said::One(time)) => format!("weekdays {}", at(time)),
        (Said::One(Rhythm::Weekly(days)), Said::One(time)) if days != 0 => format!("weekly {} {}", day_words(days), at(time)),
        _ => return None,
    };
    Spec::parse(&when).ok().filter(|spec| !spec.is_event()).map(|_| when)
}

/// The clock that the words name: a zone that is read, or words that name one and cannot be, or none (this computer's).
fn clock_of(words: &[Word]) -> Clock {
    let mut named: Vec<String> = Vec::new();
    let mut unclear: Option<String> = None;
    let mut note = |text: &str| {
        unclear.get_or_insert_with(|| crate::program_status::shown(text, 24));
    };
    for (at, word) in words.iter().enumerate() {
        let low = word.low.as_str();
        let capitals = word.said.to_ascii_uppercase();
        if matches!(low, "utc" | "gmt") {
            named.push("UTC".to_string());
        } else if (low.starts_with("utc") || low.starts_with("gmt")) && low.len() > 3 {
            // `UTC+3`: an offset is a zone that the reader of the config knows by that name; `GMT+3` it does not.
            match Zone::named(&capitals) {
                Ok(_) if low.starts_with("utc") => named.push(capitals),
                _ => note(&word.said),
            }
        } else if let Some((area, _)) = word.said.split_once('/') {
            if AREAS.contains(&area) {
                match Zone::named(&word.said) {
                    Ok(_) => named.push(word.said.clone()),
                    Err(_) => note(&word.said),
                }
            }
        } else if word.said == capitals && LOOSE_ZONES.contains(&capitals.as_str()) {
            note(&word.said);
        } else if matches!(low, "tz" | "timezone") || (low == "time" && words.get(at + 1).is_some_and(|next| next.low == "zone")) {
            note("time zone");
        }
    }
    named.dedup();
    match (named.as_slice(), unclear) {
        ([], None) => Clock::Local,
        ([one], None) => Clock::Named(one.clone()),
        (_, Some(words)) => Clock::Unclear(words),
        (_, None) => Clock::Unclear(crate::program_status::shown(&named.join(" "), 24)),
    }
}

/// A name from the first three words that are not about the time or how often: lower case letters and digits and hyphens, as the form likes a name. `automation` where there are none.
fn name_of(words: &[Word]) -> String {
    let parts: Vec<&str> = words
        .iter()
        .map(|word| word.low.as_str())
        .filter(|low| {
            low.chars().all(|ch| ch.is_ascii_alphanumeric())
                && !low.starts_with(|ch: char| ch.is_ascii_digit())
                && !NOT_A_NAME.contains(low)
                && day_after_every(low).is_none()
        })
        .take(3)
        .collect();
    let joined = parts.join("-");
    let name = crate::graphemes::head(&joined, MOST_SCHEDULE_NAME).trim_end_matches('-');
    if name.is_empty() { "automation".to_string() } else { name.to_string() }
}

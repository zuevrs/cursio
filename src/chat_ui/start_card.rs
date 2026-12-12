//! The card of a first Thread that has to fetch something before it can start (the first Claude Thread used to begin to download "the Claude SDK" with no word on screen, there was
//! no network, and it ended in an error).
//!
//! It is the card of the foot (`foot_card::FootCard`, the one recipe of every card between a Thread and its field) and it stands where the quiet line of a start stands (under the field in the
//! middle of the pane, `render`), from the moment `cursio acp` says what it is about to fetch (`Event::Fetching`, before a byte has come) until the agent says hello. It is ONE line, the arc
//! that turns as the quiet line of a start has it, then the name of the thing that the person asked for (`Claude Code on studio`: connecting to a Computer must not read as setting something
//! up there), a quiet line that says that it is being got ready and for how long (with what has come, where the folder is on this computer to be looked at), and `Stop` as a quiet word.
//! Where the size is known one sentence stands under it: how big, that it is once, and which program runs. Nothing in it is a state of the agent: no word of failure, and the wait is never
//! called an end while the program that fetches is alive; the end is the person's `Stop` or the failure that the band tells (`thread_states::adapter_words`).

use super::foot_card::{FootCard, Sign, Way};
use super::*;

/// What the card is told: who the Thread is with and where, what is about to be fetched, and how far it has come.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fetch {
    pub(super) who: String,
    /// The Computer that the Thread runs on, where it is not this one: the name that the person gave it.
    pub(super) place: Option<String>,
    /// The agent's own program is among what is fetched (nothing of the person's stands in its place).
    pub(super) whole: bool,
    /// About how many megabytes come over the line in all, none where nobody knows (a launcher that no card of ours knows).
    pub(super) mb: u32,
    /// The seconds that the fetch has gone on (`Event::Preparing`), none before the first count came.
    pub(super) secs: Option<u32>,
    /// How much of the package has come (`adapters::fetched_so_far`), once it is worth telling.
    pub(super) bytes: Option<u64>,
    /// For how many seconds the folder of the install has stood as it is (`adapters::idle_for`), where an install of Cursio's own goes on: a fetch of an agent's launcher has no folder to look at.
    pub(super) idle: Option<u32>,
}

/// The size of the whole fetch, as the card says it: `about 197 MB`, in whole megabytes, for it is a guess and `about 12.0 MB` claims more than the card knows (what has come is
/// counted to a tenth, `how_far`).
fn size_of(mb: u32) -> String {
    crate::transfer::megabytes(u64::from(mb) << 20).replace(".0 ", " ")
}

/// The title: the thing that the person asked for, which is the agent, and where it is to run when that is another computer than this. It says nothing of what is done to get it: that is the
/// quiet line's (`how_far`).
pub(super) fn title(who: &str, place: Option<&str>) -> String {
    let who = if who.trim().is_empty() { tr!("The agent") } else { who.trim() };
    match place.map(str::trim).filter(|place| !place.is_empty()) {
        Some(place) => tr_f!("{agent} on {place}", agent = who, place = place),
        None => who.to_string(),
    }
}

/// What is fetched, and how big: said under the head, where it is known, in the few words of a note and not as a sentence. Where the person's own program is used only the small part of the
/// Thread comes and that is all there is to say; where there is none the copy that the Thread brings is said to be a copy, so that nobody wonders what 200 MB is. None where nobody knows
/// what is fetched (a launcher that no card of ours knows): that it is fetched at all is then a guess, and a card that promised `once` for a guess would be wrong at every slow start.
pub(super) fn what_is_fetched(who: &str, whole: bool, mb: u32) -> Option<String> {
    if mb == 0 {
        return None;
    }
    let size = size_of(mb);
    Some(if whole {
        let who = if who.trim().is_empty() { tr!("The agent") } else { who.trim() };
        tr_f!("About {size}, once, with its own copy of {agent}", size = size, agent = who)
    } else {
        tr_f!("About {size}, once", size = size)
    })
}

/// A size stays with its unit: `197 MB` is never broken between its number and `MB` (the Russian words have the same `MB`), which a narrow pane did (`about 197` over `MB, once.`).
/// Done where the card is drawn and not in the words themselves, which stay as the tables and the tests have them.
fn with_units(text: &str) -> String {
    crate::chat_states::keep_last_two(&text.replace(" MB", "\u{a0}MB"))
}

/// How far the wait has come, in the one quiet line of the head: the time that has gone by and what has arrived, from the first moment that is worth telling. It stands at the right of the
/// title and the card's `Stop` is at the far edge, so a line that changes its length moves nothing beside it. From the first minute (`adapters::STILL_FROM`) the line says that it is still going and keeps the seconds of its time
/// (`adapters::install_time`): npm goes on for a quarter of an hour behind this card when the network does not answer, and a line that only said `1m` stood still for a minute at a time.
pub(super) fn how_far(fetch: &Fetch) -> String {
    let Some(secs) = fetch.secs.filter(|secs| *secs >= crate::adapters::COUNT_FROM) else {
        return tr!("Getting it ready\u{2026}").to_string();
    };
    let span = crate::adapters::install_time(secs);
    let still = secs >= crate::adapters::STILL_FROM;
    let line = match fetch.bytes.filter(|bytes| *bytes >= (1 << 20) && fetch.mb > 0) {
        Some(bytes) => {
            let (done, size) = (crate::transfer::megabytes(bytes), size_of(fetch.mb));
            if still {
                tr_f!("Still getting it ready\u{2026} {span}, {done} of about {size}", span = span, done = done, size = size)
            } else {
                tr_f!("Getting it ready\u{2026} {span}, {done} of about {size}", span = span, done = done, size = size)
            }
        }
        None if still => tr_f!("Still getting it ready\u{2026} {span}", span = span),
        None => tr_f!("Getting it ready\u{2026} {span}", span = span),
    };
    // A folder that has stood as it is for a minute says that nothing has come in that time, so that a fetch that sits is told as one that sits and not only as a long one.
    match fetch.idle.filter(|idle| *idle >= crate::adapters::STILL_FROM) {
        Some(idle) => tr_f!("{line}, nothing new for {idle}", line = line, idle = crate::adapters::install_time(idle)),
        None => line,
    }
}

/// The card, `width` points wide as the foot of the Thread is, with the press of `Stop` handled by `stop`.
pub(super) fn start_card(fetch: Fetch, theme: Theme, width: f32, stop: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> AnyElement {
    // `Stop` is in the head, at the right of the title: the block that this card hangs from (under the field) takes no room, so in a pane that is too low for the whole card (two panes stacked, a
    // short window) what is under the head is clipped, and what a person must always reach is the way to end the wait.
    let card = FootCard::new(theme, "chat-fetch", Sign::Working, title(&fetch.who, fetch.place.as_deref()))
        .quiet()
        .note(with_units(&how_far(&fetch)))
        .note_named("chat-fetch-count")
        .ways([Way::new("chat-fetch-stop", tr!("Stop"), stop)])
        .width(width);
    let card = match what_is_fetched(&fetch.who, fetch.whole, fetch.mb) {
        Some(said) => card.said(with_units(&said)),
        None => card,
    };
    card.element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::{ChatLog, Event, Hearing, Next};

    fn fetch(whole: bool, secs: Option<u32>, bytes: Option<u64>) -> Fetch {
        Fetch { who: "Claude Code".into(), place: None, whole, mb: if whole { 197 } else { 12 }, secs, bytes, idle: None }
    }

    #[test]
    fn the_title_names_the_agent_and_the_computer_it_is_to_run_on_and_nothing_of_what_is_done() {
        assert_eq!(title("Claude Code", None), "Claude Code", "on this computer the agent's name is all there is to say");
        let there = title("Claude Code", Some("studio"));
        assert!(there.contains("Claude Code") && there.contains("studio"), "{there}");
        assert_eq!(title("Claude Code", Some("  ")), "Claude Code", "a computer that has no name is none");
        // A Thread that does not know its agent yet is named for what it is.
        assert!(!title("  ", None).trim().is_empty() && !title("  ", None).contains("  "), "{}", title("  ", None));
    }

    #[test]
    fn the_card_says_what_is_fetched_how_big_and_how_far_it_has_come() {
        // The words say the size, and name the agent only where a copy of its own program comes with the Thread (nothing of the person's stands in its place); where the person's own program runs
        // there is only the small part of the Thread to fetch and nothing more to say of it.
        let whole = what_is_fetched("Claude Code", true, 197).expect("a size that is known is told");
        assert!(whole.contains("197 MB") && !whole.contains("12 MB") && whole.contains("Claude Code"), "{whole}");
        let lean = what_is_fetched("Claude Code", false, 12).expect("a size that is known is told");
        // MENDED to the new fact: the size said is a whole number of megabytes, `12 MB`, not `12.0 MB` (the card says what it knows, and a guess is not claimed to a tenth), and it is all that the
        // lean card says: where the person's own program runs, no program is named.
        assert!(lean.contains("12 MB") && !lean.contains("12.0") && !lean.contains("Claude Code") && lean != whole, "{lean}");
        // MENDED to the new fact: a launcher whose size nobody knows says nothing under the head, where it said that it downloads once (a promise that a slow start of a package that `npx` has already broke).
        assert_eq!(what_is_fetched("Claude Code", true, 0), None);
        // Nothing of how far it has come before the third second, then the time, then what has arrived of what was said: digits that the card keeps in one place.
        let early = how_far(&fetch(true, None, None));
        assert_eq!(how_far(&fetch(true, Some(2), Some(5 << 20))), early, "the first seconds say no number");
        let timed = how_far(&fetch(true, Some(14), None));
        assert!(timed.contains("14s") && !timed.contains("MB"), "{timed}");
        assert_eq!(how_far(&fetch(true, Some(14), Some(100 << 10))), timed, "a first hundred kilobytes is no news");
        let far = how_far(&fetch(true, Some(41), Some(8 << 20)));
        assert!(far.contains("41s") && far.contains("8.0 MB") && far.contains("197 MB"), "{far}");
        // A size that nobody knows is not counted against: what has come is told as time alone.
        let unknown = Fetch { mb: 0, ..fetch(true, Some(41), Some(8 << 20)) };
        assert!(!how_far(&unknown).contains("MB"), "{}", how_far(&unknown));
    }

    #[test]
    fn a_size_stays_with_its_unit_and_the_last_two_words_stay_together() {
        let words = "About 197 MB, once, with its own copy";
        let kept = with_units(words);
        assert_eq!(kept.replace('\u{a0}', " "), words, "only spaces that do not break were put in");
        assert!(kept.contains("197\u{a0}MB") && !kept.contains("197 MB"), "{kept:?}");
        assert!(kept.ends_with("own\u{a0}copy"), "the last two words stay together: {kept:?}");
        let count = with_units(&how_far(&fetch(true, Some(41), Some(8 << 20))));
        assert!(count.contains("8.0\u{a0}MB") && count.contains("197\u{a0}MB") && !count.contains(" MB"), "{count:?}");
    }

    #[test]
    fn the_count_changes_its_head_once_at_the_first_minute_and_goes_on_with_the_seconds() {
        // npm gives a network that does not answer a quarter of an hour: from the first minute the line says that it is still going, and its seconds go on (b5911). The head (what comes
        // before the ellipsis) is told from the rest, and no word of it is pinned.
        let head = |line: &str| line.split('\u{2026}').next().unwrap_or("").to_string();
        let stalled = crate::adapters::STILL_FROM;
        for bytes in [None, Some(8u64 << 20)] {
            let at = |secs: u32| how_far(&fetch(true, Some(secs), bytes));
            assert_eq!(head(&at(3)), head(&at(stalled - 1)), "the head is one head up to the minute");
            assert_eq!(head(&at(stalled)), head(&at(125)), "and from the minute on it is another one that stays");
            assert_eq!(head(&at(stalled)), head(&at(900)));
            assert_ne!(head(&at(stalled - 1)), head(&at(stalled)), "the minute changes it");
            assert_ne!(at(61), at(62), "the seconds go on after the minute");
            assert!(at(75).contains(&crate::adapters::install_time(75)), "{}", at(75));
        }
        // What has come stays beside the time, as before the minute.
        let late = how_far(&fetch(true, Some(125), Some(8 << 20)));
        assert!(late.contains(&crate::transfer::megabytes(8 << 20)) && late.contains(&size_of(197)), "{late}");
        // The words of the first seconds are the words of a Thread that has been told nothing yet.
        assert_eq!(head(&how_far(&fetch(true, None, None))), head(&how_far(&fetch(true, Some(3), None))));
    }

    #[test]
    fn what_a_start_is_about_to_fetch_is_kept_for_the_card_until_the_agent_says_hello_and_is_no_part_of_the_conversation() {
        let mut log = ChatLog::default();
        log.apply(Event::Reset);
        log.apply(Event::Fetching { mb: 197, whole: true });
        log.apply(Event::Preparing { who: "Claude Code".into(), secs: 4 });
        assert_eq!(log.fetching, Some((197, true)));
        assert_eq!(log.who, "Claude Code", "the card has the agent's name before the agent says who it is");
        assert!(log.items.is_empty(), "it is no row of the Thread");
        log.apply(Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: None });
        assert_eq!(log.fetching, None, "the first hello ends it");
        assert_eq!(log.preparing, None);

        // A window that is told it before the conversation begins takes it and asks for nothing more; one that waits for the program to begin again takes nothing, as it takes nothing else.
        let mut hearing = Hearing::default();
        assert_eq!(hearing.hear(&Event::Fetching { mb: 12, whole: false }), Next::Take);
    }
}

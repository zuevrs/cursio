//! The chips that narrow the words of the Threads (project, agent, author, period, archive): how each turns, what each leaves of the list, what each can be turned to, what the list says when the chips
//! leave nothing, and the messages that stand next to the one that is lit. The logic of it, with no window: the Threads are made by hand, with a time for some of their messages and none for others.

use super::*;
use crate::session_index::{Archive, Facets, Index, Narrowing, Period, Record, Said, Scope, Who};
use crate::sessions::Product;
use filters::{Chip, Offered};
use std::num::NonZeroU32;

const NOW: u64 = 1_800_000_000;

/// A message said `ago` seconds before `NOW`, or one whose line has no time.
fn said(who: Who, ago: Option<u64>, text: &str) -> Said {
    Said { who, at: ago.and_then(|ago| NonZeroU32::new((NOW - ago) as u32)), text: text.into() }
}

fn thread(product: Product, id: &str, cwd: &str, ago: u64, len: u64, messages: Vec<Said>) -> Arc<Record> {
    Arc::new(Record {
        product,
        id: id.to_string(),
        cwd: cwd.to_string(),
        title: format!("Thread {id}"),
        at: NOW - ago,
        // A hit is only found while the file of its Thread is there.
        file: std::env::current_exe().unwrap_or_else(|_| PathBuf::from("/bin/sh")),
        len,
        stamp: 1,
        messages,
    })
}

/// Three Threads that say `cache`: `a1` of Claude in `/work/api`, an hour old, of four messages; `c1` of Codex in `/work/web`, ten days old; `c2` of Codex in `/work/api`, five days old, whose one
/// message has no time of its own.
fn records(len: u64) -> Vec<Arc<Record>> {
    vec![
        thread(
            Product::Claude,
            "a1",
            "/work/api",
            3_500,
            len,
            vec![
                said(Who::You, Some(3_700), "hello there"),
                said(Who::Agent, Some(3_650), "hi"),
                said(Who::You, Some(3_600), "please clear the cache"),
                said(Who::Agent, Some(3_500), "the cache is cleared"),
            ],
        ),
        thread(
            Product::Codex,
            "c1",
            "/work/web",
            864_000,
            len,
            vec![said(Who::You, Some(864_100), "the cache keeps growing"), said(Who::Agent, Some(864_000), "I will look at the cache")],
        ),
        thread(Product::Codex, "c2", "/work/api", 432_000, len, vec![said(Who::Agent, None, "cache warmed")]),
    ]
}

fn scope() -> Arc<Scope> {
    Arc::new(Scope {
        projects: vec![(PathBuf::from("/work/api"), vec![PathBuf::from("/work/api")]), (PathBuf::from("/work/web"), vec![PathBuf::from("/work/web")])],
        now: NOW,
        ..Scope::default()
    })
}

fn one_of(len: u64, narrowing: Narrowing) -> One {
    One { sources: Sources { words: Some(Arc::new(Index::build(records(len)))), scope: Some(scope()), narrowing, ..Sources::default() }, recent: Vec::new() }
}

/// The Threads that the rows of `cache` are of, by their ids, in alphabetical order.
fn found(narrowing: Narrowing) -> Vec<String> {
    let rows = search(&[], &one_of(1, narrowing), Narrow::Words, "cache");
    let mut ids: Vec<String> = rows
        .iter()
        .filter_map(|row| match &row.entry.choice {
            Choice::Words(hit) => Some(hit.id.clone()),
            _ => None,
        })
        .collect();
    ids.sort();
    ids
}

fn hit_of(rows: &[Row], id: &str) -> crate::session_index::Hit {
    rows.iter()
        .find_map(|row| match &row.entry.choice {
            Choice::Words(hit) if hit.id == id => Some((**hit).clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no row is of {id}"))
}

fn project(folder: &str) -> Narrowing {
    Narrowing { project: Some(PathBuf::from(folder)), ..Narrowing::default() }
}

#[test]
fn a_chip_turns_through_off_and_each_value_it_can_have_and_comes_round_both_ways() {
    let offered = Offered { projects: vec![PathBuf::from("/work/api"), PathBuf::from("/work/web")], agents: vec![Product::Codex, Product::Claude] };
    let mut narrowing = Narrowing::default();
    let mut seen = Vec::new();
    for _ in 0..4 {
        filters::turn(&mut narrowing, Chip::Project, true, &offered);
        seen.push(narrowing.project.clone());
    }
    assert_eq!(seen, [Some(PathBuf::from("/work/api")), Some(PathBuf::from("/work/web")), None, Some(PathBuf::from("/work/api"))]);
    narrowing.project = None;
    filters::turn(&mut narrowing, Chip::Project, false, &offered);
    assert_eq!(narrowing.project, Some(PathBuf::from("/work/web")), "the other way round, off is followed by the last value");

    for expected in [Some(Product::Codex), Some(Product::Claude), None] {
        filters::turn(&mut narrowing, Chip::Agent, true, &offered);
        assert_eq!(narrowing.agent, expected);
    }
    for expected in [Some(Who::You), Some(Who::Agent), None] {
        filters::turn(&mut narrowing, Chip::Author, true, &offered);
        assert_eq!(narrowing.author, expected);
    }
    filters::turn(&mut narrowing, Chip::Author, false, &offered);
    assert_eq!(narrowing.author, Some(Who::Agent));
    for expected in [Period::Day, Period::Week, Period::Month, Period::Year, Period::Any] {
        filters::turn(&mut narrowing, Chip::Period, true, &offered);
        assert_eq!(narrowing.period, expected);
    }
    for expected in [Archive::Hidden, Archive::Only, Archive::Included] {
        filters::turn(&mut narrowing, Chip::Archive, true, &offered);
        assert_eq!(narrowing.archive, expected);
    }
    // A value that the other chips have left no Thread of can still be left, and come back to: it stands first after off.
    narrowing.project = Some(PathBuf::from("/work/gone"));
    filters::turn(&mut narrowing, Chip::Project, true, &offered);
    assert_eq!(narrowing.project, Some(PathBuf::from("/work/api")));
    narrowing.project = Some(PathBuf::from("/work/gone"));
    filters::turn(&mut narrowing, Chip::Project, false, &offered);
    assert_eq!(narrowing.project, None);
}

#[test]
fn a_chip_says_its_value_while_it_is_on_and_a_script_reads_them_in_words_that_do_not_change() {
    let off = Narrowing::default();
    let by_folder = |folder: &Path| folder.display().to_string();
    for chip in Chip::ALL {
        assert_eq!(filters::said(&off, chip, by_folder), None, "{chip:?} is off");
    }
    assert_eq!(filters::plain(&off), "none");
    let on = Narrowing { project: Some(PathBuf::from("/work/api")), agent: Some(Product::Codex), author: Some(Who::You), period: Period::Week, archive: Archive::Hidden };
    for chip in Chip::ALL {
        assert!(filters::said(&on, chip, by_folder).is_some_and(|said| !said.is_empty()), "{chip:?} is on");
    }
    assert_eq!(filters::plain(&on), "project=/work/api agent=codex author=you period=week archive=hidden");
    assert_eq!(filters::said(&on, Chip::Project, |_| "API".to_string()).as_deref(), Some("API"), "a project is said as the lists call it");
    // Each chip has its own name for a script, and the keys number them in the order they stand.
    let slugs: Vec<&str> = Chip::ALL.iter().map(|chip| chip.slug()).collect();
    assert_eq!(slugs, ["project", "agent", "author", "period", "archive"]);
}

#[test]
fn each_chip_narrows_the_words_and_all_of_them_narrow_together() {
    assert_eq!(found(Narrowing::default()), ["a1", "c1", "c2"], "nothing is asked: the search as it was");
    assert_eq!(found(project("/work/api")), ["a1", "c2"]);
    assert_eq!(found(Narrowing { agent: Some(Product::Codex), ..Narrowing::default() }), ["c1", "c2"]);
    // The author is the one who said the message that says the words: the Thread in which only the agent said them is not one of the person's.
    assert_eq!(found(Narrowing { author: Some(Who::You), ..Narrowing::default() }), ["a1", "c1"]);
    assert_eq!(found(Narrowing { author: Some(Who::Agent), ..Narrowing::default() }), ["a1", "c1", "c2"]);
    // A message that says no time of its own is judged by the time of its Thread.
    assert_eq!(found(Narrowing { period: Period::Day, ..Narrowing::default() }), ["a1"]);
    assert_eq!(found(Narrowing { period: Period::Week, ..Narrowing::default() }), ["a1", "c2"]);
    assert_eq!(found(Narrowing { period: Period::Month, ..Narrowing::default() }), ["a1", "c1", "c2"]);
    assert_eq!(found(Narrowing { period: Period::Year, ..Narrowing::default() }), ["a1", "c1", "c2"]);
    // All of them at once, and the one that leaves nothing.
    assert_eq!(found(Narrowing { agent: Some(Product::Codex), project: Some(PathBuf::from("/work/api")), period: Period::Week, ..Narrowing::default() }), ["c2"]);
    assert!(found(Narrowing { agent: Some(Product::Claude), author: Some(Who::You), project: Some(PathBuf::from("/work/web")), ..Narrowing::default() }).is_empty());
}

#[test]
fn a_row_says_when_the_message_was_said_and_that_it_is_not_known_where_the_line_of_the_message_has_no_time() {
    let rows = search(&[], &one_of(1, Narrowing::default()), Narrow::Words, "cache");
    let now = std::time::UNIX_EPOCH + Duration::from_secs(NOW);
    let (known, unknown) = (hit_of(&rows, "a1"), hit_of(&rows, "c2"));
    assert_eq!((known.said_at, unknown.said_at), (Some(NOW - 3_600), None), "the time of the message, and never the time of its Thread");
    let when = |seconds: u64| crate::elapsed::ago_at(now, crate::asked::time_of_secs(seconds).unwrap());
    let known_row = Entry::words(&known, now, "api").detail.unwrap_or_default();
    assert!(known_row.contains(&when(NOW - 3_600)), "{known_row}");
    let unknown_row = Entry::words(&unknown, now, "api").detail.unwrap_or_default();
    assert!(unknown_row.contains(&*tr!("time unknown")), "{unknown_row}");
    assert!(!unknown_row.contains(&when(NOW - 432_000)), "the time of the Thread is not told for the message: {unknown_row}");
}

#[test]
fn what_a_chip_can_be_turned_to_is_what_the_look_found_each_counted_without_its_own_narrowing() {
    let one = one_of(1, Narrowing { agent: Some(Product::Codex), ..Narrowing::default() });
    search(&[], &one, Narrow::Words, "cache");
    let facets = one.sources.looked.facets();
    // The agent chip is counted without the narrowing by agent, so that another agent can be turned to without taking this one off first.
    assert_eq!(facets.agents, [(Product::Codex, 2), (Product::Claude, 1)]);
    // The project chip is counted with the narrowing by agent that is on: no project is offered that would leave nothing.
    assert_eq!(facets.projects, [(PathBuf::from("/work/api"), 1), (PathBuf::from("/work/web"), 1)]);
    let offered = Offered::of(&facets, one.sources.scope.as_deref());
    assert_eq!(offered.agents, [Product::Codex, Product::Claude], "the one with the most Threads first");
    // Before anything was looked for the chips offer what the window lists.
    let before = Offered::of(&Facets::default(), one.sources.scope.as_deref());
    assert_eq!(before.projects, [PathBuf::from("/work/api"), PathBuf::from("/work/web")]);
}

#[test]
fn a_chip_that_is_on_leaves_only_the_values_of_the_others_to_turn_to() {
    let one = one_of(1, Narrowing { agent: Some(Product::Claude), ..Narrowing::default() });
    search(&[], &one, Narrow::Words, "cache");
    let offered = Offered::of(&one.sources.looked.facets(), one.sources.scope.as_deref());
    assert_eq!(offered.projects, [PathBuf::from("/work/api")], "no Thread of Claude is in the other project: turning to it would lead to nothing");
}

#[test]
fn with_a_chip_on_the_line_for_no_thread_says_so_and_a_chip_is_what_to_take_off() {
    let open = one_of(1, Narrowing::default());
    let on = one_of(1, Narrowing { agent: Some(Product::Claude), author: Some(Who::Agent), project: Some(PathBuf::from("/work/web")), ..Narrowing::default() });
    assert!(search(&[], &on, Narrow::Words, "cache").is_empty());
    let (without_chips, hint_without) = nothing_in_one(&open, Narrow::Words, "zebrafish");
    let (with_chips, hint_with) = nothing_in_one(&on, Narrow::Words, "cache");
    assert_ne!(with_chips, without_chips, "what the chips left out is not the same as no Thread that says the words");
    assert!(hint_with.is_some() && hint_without.is_none(), "the line says what to do about the chips");
    assert!(!search(&[], &open, Narrow::Words, "cache").is_empty(), "turned off, the Threads are back");
}

#[test]
fn the_strip_is_what_the_index_holds_next_to_the_lit_message_and_none_for_a_thread_that_is_not_as_the_row_saw_it() {
    let one = one_of(1, Narrowing::default());
    let rows = search(&[], &one, Narrow::Words, "cache");
    let long = near::around(&one, &hit_of(&rows, "a1")).expect("a Thread of four messages has neighbours");
    assert_eq!((long.before.len(), long.after.len()), (2, 1), "two before the message that was found, and the one after it");
    assert_eq!(long.found.who, Who::You);
    let short = near::around(&one, &hit_of(&rows, "c1")).expect("the first message of a Thread of two has the second next to it");
    assert_eq!((short.before.len(), short.after.len()), (0, 1));
    assert!(near::around(&one, &hit_of(&rows, "c2")).is_none(), "the one message of a Thread has nothing next to it");
    // Asked again for the same row, the strip that was made is the one that is given.
    assert_eq!(near::around(&one, &hit_of(&rows, "a1")), Some(long));
    // The Thread was written to since (the index that the palette has now is another): the strip that was made for the other is not given.
    let mut written_to = one_of(2, Narrowing::default());
    written_to.sources.looked = one.sources.looked.clone();
    assert!(near::around(&written_to, &hit_of(&rows, "a1")).is_none());
    // The window may not look through it any more: the account in use keeps its Threads somewhere else.
    let mut elsewhere = one_of(1, Narrowing::default());
    elsewhere.sources.scope = Some(Arc::new(Scope { accounts: vec![(Product::Claude, PathBuf::from("/another/account"))], ..Scope::default() }));
    assert!(near::around(&elsewhere, &hit_of(&rows, "a1")).is_none());
}

/// Whether no two of the stops are one place (`os_fs::same_place`).
fn each_a_place_of_its_own(stops: &[PathBuf]) -> bool {
    stops.iter().enumerate().all(|(at, stop)| stops[at + 1..].iter().all(|other| !crate::os_fs::same_place(stop, other)))
}

/// Whether the presses of the Project chip in one direction, from where `began` has it, go round the ring of `offered` once: in the `offered.projects.len() + 1` presses of a round each folder that is offered is turned to once, and off once.
fn goes_round_once(began: &Narrowing, offered: &Offered, forward: bool) -> bool {
    let mut narrowing = began.clone();
    let mut seen: Vec<Option<PathBuf>> = Vec::new();
    for _ in 0..=offered.projects.len() {
        filters::turn(&mut narrowing, Chip::Project, forward, offered);
        seen.push(narrowing.project.clone());
    }
    let off = seen.iter().filter(|stop| stop.is_none()).count();
    off == 1 && offered.projects.iter().all(|stop| seen.iter().flatten().filter(|folder| crate::os_fs::same_place(stop, folder)).count() == 1)
}

/// The Threads that say `cache` in `one`, by their ids in alphabetical order, as the chips narrow them now.
fn said_cache_in(one: &One) -> Vec<String> {
    let mut ids: Vec<String> = search(&[], one, Narrow::Words, "cache")
        .iter()
        .filter_map(|row| match &row.entry.choice {
            Choice::Words(hit) => Some(hit.id.clone()),
            _ => None,
        })
        .collect();
    ids.sort();
    ids
}

#[test]
fn a_folder_that_the_window_holds_two_ways_is_one_stop_of_the_project_chip_before_the_look_after_it_and_after_back() {
    let (listed, shell, long, archive) = (r"C:\Work\Api", r"c:\work\api", r"\\?\C:\Work\Api", r"D:\Archive\Old App");
    let window = |folders: &[&str]| {
        Arc::new(Scope { projects: folders.iter().map(|folder| (PathBuf::from(folder), vec![PathBuf::from(folder)])).collect(), now: NOW, ..Scope::default() })
    };
    let in_folder = |product: Product, id: &str, cwd: &str, ago: u64| thread(product, id, cwd, ago, 1, vec![said(Who::You, Some(ago + 10), "please clear the cache")]);
    // Threads that say `cache`: three of the folder, as the agents that wrote them wrote it, and one of the folder of another drive. The window lists the folders and no more.
    let threads = vec![
        in_folder(Product::Claude, "a1", listed, 3_500),
        in_folder(Product::Codex, "a2", shell, 3_600),
        in_folder(Product::Codex, "a3", long, 3_700),
        in_folder(Product::Codex, "b1", archive, 3_800),
    ];
    let mut one = One { sources: Sources { words: Some(Arc::new(Index::build(threads))), scope: Some(window(&[listed, archive])), ..Sources::default() }, recent: Vec::new() };
    let offered = |one: &One| Offered::of(&one.sources.looked.facets(), one.sources.scope.as_deref());
    // Nothing was looked for: the chip is offered what the window lists, and it is turned to the first folder.
    let first = offered(&one);
    assert_eq!(first.projects, [PathBuf::from(listed), PathBuf::from(archive)]);
    filters::turn(&mut one.sources.narrowing, Chip::Project, true, &first);
    assert_eq!(one.sources.narrowing.project, Some(PathBuf::from(listed)));
    // A message of that folder is gone to, and two panes work in it, their folders written two other ways (small letters, the long form of a canonical path). Back brings the search in front as it was left, and what it
    // looks through is made again.
    one.sources.scope = Some(window(&[listed, archive, shell, long]));
    let kept = one.sources.narrowing.clone();
    assert_eq!(kept.project, Some(PathBuf::from(listed)), "the chip stands on the folder as it was turned to");
    let stops_in_all = if cfg!(windows) { 2 } else { 4 };
    // The look has not come yet: the window's list is offered, and the folder is one stop of it where Windows takes the ways for one place (a Unix tells them apart: four folders).
    let listing = offered(&one);
    assert!(each_a_place_of_its_own(&listing.projects), "{:?}", listing.projects);
    assert_eq!(listing.projects.len(), stops_in_all, "{:?}", listing.projects);
    assert!(goes_round_once(&kept, &listing, true), "forward through {:?}", listing.projects);
    assert!(goes_round_once(&kept, &listing, false), "back through {:?}", listing.projects);
    // The look comes late, as the chip narrows it: the Threads of the folder are found whichever way their agents wrote it (a Unix finds the ones that wrote it as it was turned to), and the chip is offered what the look found.
    let expected: &[&str] = if cfg!(windows) { &["a1", "a2", "a3"] } else { &["a1"] };
    assert_eq!(said_cache_in(&one), expected);
    let found = offered(&one);
    assert!(each_a_place_of_its_own(&found.projects), "{:?}", found.projects);
    assert_eq!(found.projects.len(), stops_in_all, "{:?}", found.projects);
    assert!(goes_round_once(&kept, &found, true), "forward through {:?}", found.projects);
    assert!(goes_round_once(&kept, &found, false), "back through {:?}", found.projects);
    assert_eq!(one.sources.narrowing, kept, "the look leaves the chips as they were");
    // The next press, whichever way, is another folder and not the same one again; the Threads of it are found, and the words that were typed are the same.
    for forward in [true, false] {
        let mut narrowing = kept.clone();
        filters::turn(&mut narrowing, Chip::Project, forward, &found);
        assert!(narrowing.project.as_deref().is_none_or(|now| !crate::os_fs::same_place(now, Path::new(listed))), "forward {forward}: {:?}", narrowing.project);
    }
    filters::turn(&mut one.sources.narrowing, Chip::Project, true, &found);
    if cfg!(windows) {
        assert_eq!(one.sources.narrowing.project, Some(PathBuf::from(archive)), "the folder that stands after it, and not its other ways");
        assert_eq!(said_cache_in(&one), ["b1"]);
    }
}

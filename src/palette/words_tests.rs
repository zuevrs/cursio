//! The words that were said in the Threads, in the one search (find anything): they are looked for after everything else and shown under
//! it, a title that matches is always above a message that does, a prefix of their own looks for them and nothing else, a row is one
//! Thread with the sentence that says the words, and nothing that was typed to find one is kept among what was picked lately.

use super::*;
use crate::session_index::{Index, Record, Said, Who};
use crate::sessions::Product;

/// A Thread that is in the index, whose file is one that is there (a hit is only shown while its file is).
fn thread(id: &str, at: u64, title: &str, messages: &[(Who, &str)]) -> Arc<Record> {
    Arc::new(Record {
        product: Product::Claude,
        id: id.to_string(),
        cwd: "/work/cursio".to_string(),
        title: title.to_string(),
        at,
        file: std::env::current_exe().unwrap(),
        len: 1,
        stamp: 1,
        messages: messages.iter().map(|(who, text)| Said { who: *who, at: None, text: (*text).into() }).collect(),
    })
}

fn one_with(records: Vec<Arc<Record>>) -> One {
    One { sources: Sources { words: Some(Arc::new(Index::build(records))), ..Sources::default() }, recent: Vec::new() }
}

fn session_entry(id: &str, title: &str) -> Entry {
    session_of(Product::Codex, id, title)
}

fn session_of(product: Product, id: &str, title: &str) -> Entry {
    let past = crate::sessions::Past {
        product,
        id: id.to_string(),
        title: title.to_string(),
        cwd: PathBuf::from("/work/api"),
        at: UNIX_EPOCH,
        file: None,
        archived: false,
        named: false,
    };
    Entry::session(&past, title, "api", "3d ago")
}

fn groups_of(rows: &[Row]) -> Vec<&'static str> {
    let mut groups: Vec<&'static str> = Vec::new();
    for row in rows {
        if groups.last() != Some(&row.group) {
            groups.push(row.group);
        }
    }
    groups
}

fn is_words(row: &Row) -> bool {
    matches!(row.entry.choice, Choice::Words(_))
}

const NOW: u64 = 1_800_000_000;

#[test]
fn a_thread_that_is_among_the_sessions_by_its_title_is_not_said_again_by_its_first_ask() {
    let entries = vec![session_of(Product::Claude, "t1", "Clear the cache"), session_of(Product::Claude, "t2", "Clear the cache again")];
    let one = one_with(vec![
        // Its title is its first ask, which says `cache`; so does the answer, and the answer is what the Threads add under the title.
        thread("t1", NOW - 600, "Clear the cache", &[(Who::You, "Clear the cache"), (Who::Agent, "The cache folder is gone.")]),
        // Only its first ask says it, and the row of the Sessions has that whole.
        thread("t2", NOW - 700, "Clear the cache again", &[(Who::You, "Clear the cache again"), (Who::Agent, "Done.")]),
    ]);
    let rows = search(&entries, &one, Narrow::All, "cache");
    assert_eq!(groups_of(&rows), vec!["Sessions", "In Threads"], "{:?}", groups_of(&rows));
    let said: Vec<(&str, crate::session_index::Who)> = rows
        .iter()
        .filter_map(|row| match &row.entry.choice {
            Choice::Words(hit) => Some((hit.id.as_str(), hit.who)),
            _ => None,
        })
        .collect();
    assert_eq!(said, vec![("t1", Who::Agent)]);
    // The prefix of the words is only the words: no row above stands for a Thread there, so each is found by its message.
    let only = search(&entries, &one, Narrow::Words, "cache");
    assert_eq!(only.iter().filter(|row| is_words(row)).count(), 2);
}

#[test]
fn a_thread_whose_row_of_the_sessions_is_cut_is_still_found_by_its_first_ask() {
    // Four Threads whose titles say `cache`: the Sessions show three, and the fourth is no row there, so the words are all it has.
    let entries: Vec<Entry> = (1..=4).map(|n| session_of(Product::Claude, &format!("t{n}"), &format!("Clear the cache {n}"))).collect();
    let one = one_with((1..=4).map(|n| thread(&format!("t{n}"), NOW - n * 60, &format!("Clear the cache {n}"), &[(Who::You, &format!("Clear the cache {n}"))])).collect());
    let rows = search(&entries, &one, Narrow::All, "cache");
    let listed: Vec<String> = rows
        .iter()
        .filter_map(|row| match &row.entry.choice {
            Choice::Session(past) => Some(past.id.clone()),
            _ => None,
        })
        .collect();
    let said: Vec<String> = rows
        .iter()
        .filter_map(|row| match &row.entry.choice {
            Choice::Words(hit) => Some(hit.id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(listed.len(), 3, "{listed:?}");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(!listed.contains(&said[0]), "the Thread that the Sessions do not list is the one the words bring: {listed:?} {said:?}");
}

#[test]
fn what_was_said_is_under_everything_else_and_a_title_that_matches_is_above_a_message_that_does() {
    let entries = vec![session_entry("s1", "fix the cache"), Entry::tab(0, "cache warmers", Some("api"))];
    let one = one_with(vec![
        thread("t1", NOW - 600, "Lockfile chores", &[(Who::You, "why does the cache miss on every run"), (Who::Agent, "the cache key has a timestamp in it")]),
        thread("t2", NOW - 300, "Other", &[(Who::Agent, "nothing to see")]),
    ]);
    let rows = search(&entries, &one, Narrow::All, "cache");
    // The groups that look at titles are first, and the Threads that say it are the last group, whatever the rest matched as well as.
    assert_eq!(groups_of(&rows).last().copied(), Some("In Threads"), "{:?}", groups_of(&rows));
    let first_message = rows.iter().position(is_words).expect("a message says it");
    assert!(rows[..first_message].iter().all(|row| !is_words(row)) && rows[first_message..].iter().all(is_words), "message rows come only below the others");
    assert!(first_message >= 2, "the session and the tab that match by title are above: {:?}", groups_of(&rows));
    // One row for the Thread, whatever number of its messages say it.
    assert_eq!(rows.iter().filter(|row| is_words(row)).count(), 1);
}

#[test]
fn with_no_index_or_no_word_worth_looking_for_there_is_no_message_row() {
    let entries = vec![Entry::tab(0, "cache", None)];
    let none = One { sources: Sources::default(), recent: Vec::new() };
    assert!(search(&entries, &none, Narrow::All, "cache").iter().all(|row| !is_words(row)));
    let one = one_with(vec![thread("t1", NOW, "T", &[(Who::You, "a cache of it all")])]);
    // One letter, and two, are not looked for in the words: a message that holds `it` is no hit.
    for query in ["a", "it", "a b", "  ", ""] {
        assert!(search(&entries, &one, Narrow::All, query).iter().all(|row| !is_words(row)), "{query:?}");
    }
    assert!(search(&entries, &one, Narrow::Words, "it").is_empty());
    assert!(search(&entries, &one, Narrow::Words, "").is_empty(), "the prefix alone lists nothing: the words are looked for");
}

#[test]
fn a_prefix_of_their_own_looks_in_the_words_and_nowhere_else_and_the_list_is_flat() {
    let entries = vec![session_entry("s1", "fix the cache"), Entry::tab(0, "cache warmers", Some("api")), Entry::command(Command::NewTab)];
    let one = one_with(vec![thread("t1", NOW, "A Thread", &[(Who::Agent, "the cache is warm")])]);
    let rows = search(&entries, &one, Narrow::Words, "cache");
    assert_eq!(rows.len(), 1);
    assert!(is_words(&rows[0]) && rows[0].group.is_empty(), "flat: no heading");
    // The other prefixes do not look in the words.
    for narrow in [Narrow::Commands, Narrow::Agents, Narrow::Tabs, Narrow::Files, Narrow::History] {
        assert!(search(&entries, &one, narrow, "cache").iter().all(|row| !is_words(row)), "{narrow:?}");
    }
    assert_eq!(goto::split("\"cache warm"), (Narrow::Words, "cache warm"));
}

#[test]
fn eight_rows_and_a_line_for_the_rest_which_the_prefix_lists_whole() {
    let records: Vec<Arc<Record>> =
        (0..12).map(|n| thread(&format!("t{n}"), NOW - n as u64 * 100, &format!("Thread {n}"), &[(Who::Agent, "the lockfile was regenerated")])).collect();
    let one = one_with(records);
    let rows = search(&[], &one, Narrow::All, "lockfile");
    assert_eq!(rows.iter().filter(|row| is_words(row)).count(), 8);
    let more = rows.last().unwrap();
    assert!(matches!(more.entry.choice, Choice::More { narrow: Narrow::Words, count: 4 }), "{:?}", more.entry.choice);
    assert_eq!((more.entry.title.as_str(), more.group), ("4 more Threads", "In Threads"));
    assert_eq!(more.entry.detail.as_deref(), Some("\""));
    // The newest Thread of those that say it as well as the others is first.
    assert!(matches!(&rows[0].entry.choice, Choice::Words(hit) if hit.id == "t0"));
    // The key of the line sets the prefix and keeps the words: all twelve, flat.
    let all = search(&[], &one, Narrow::Words, "lockfile");
    assert_eq!(all.len(), 12);
    assert!(all.iter().all(|row| is_words(row) && row.group.is_empty()));
}

#[test]
fn a_row_is_the_sentence_with_the_words_lit_and_whose_it_is_where_and_when() {
    let one = one_with(vec![thread(
        "t1",
        NOW - 3 * 86_400,
        "Lockfile chores for the release",
        &[(Who::You, "please regenerate the lockfile before the release"), (Who::Agent, "done")],
    )]);
    let rows = search(&[], &one, Narrow::All, "lockfile release");
    let row = rows.iter().find(|row| is_words(row)).expect("a message says both");
    assert!(row.entry.title.contains("lockfile") && row.entry.title.contains("release"), "{}", row.entry.title);
    // Every letter that is lit is a letter of a word that was typed.
    assert!(!row.matched.is_empty());
    let letters: Vec<char> = row.entry.title.chars().collect();
    let lit: String = row.matched.iter().map(|at| letters[*at]).collect();
    assert!(lit.chars().all(|letter| "lockfilerease".contains(letter)), "{lit}");
    let detail = row.entry.detail.as_deref().unwrap();
    // Whose it is, how long ago, the project, and the name of the Thread last: a narrow row cuts the line at its end, and the name is what it cuts.
    assert!(detail.starts_with("You \u{b7} "), "{detail}");
    assert!(detail.contains(" \u{b7} cursio \u{b7} Lockfile chores for the "), "{detail}");
    assert!(detail.ends_with('\u{2026}'), "a long name of a Thread is cut with an ellipsis, at the end of the line: {detail}");
    assert_eq!(row.entry.copy.as_deref(), Some(row.entry.title.as_str()), "the sentence is what is copied");
    assert_eq!(probe_name(&row.entry.choice, &mut HashMap::new()), "palette-words-0");
    assert_eq!(icon_for(&row.entry.choice), crate::mark::auto_logo("claude").unwrap_or(assets::BOT));
    // The agent's own words carry no `You`.
    let said = one_with(vec![thread("t2", NOW, "Short", &[(Who::Agent, "the lockfile is stale")])]);
    let rows = search(&[], &said, Narrow::All, "lockfile");
    let detail = rows[0].entry.detail.as_deref().unwrap();
    assert!(detail.ends_with("\u{b7} cursio \u{b7} Short"), "the agent's own words begin with how long ago, not with You: {detail}");
    assert!(!detail.starts_with("You"), "{detail}");
}

#[test]
fn what_was_typed_to_find_a_message_is_never_kept_among_what_was_picked_lately() {
    let one = one_with(vec![thread("t1", NOW, "T", &[(Who::Agent, "the lockfile is stale")])]);
    let rows = search(&[], &one, Narrow::All, "lockfile");
    let row = rows.iter().find(|row| is_words(row)).unwrap();
    // `show_palette` keeps a pick by its key: a row of the words has none, so it is not kept, and so the words typed for it are not either.
    assert_eq!(row.entry.choice.key(), None);
    assert_eq!(row.entry.choice.kind(), Some(Kind::Words));
    // Nor is the line that stands for the rest of them.
    let many = one_with((0..10).map(|n| thread(&format!("t{n}"), NOW - n, "T", &[(Who::Agent, "lockfile again")])).collect());
    let rows = search(&[], &many, Narrow::All, "lockfile");
    assert_eq!(rows.last().unwrap().entry.choice.key(), None);
    // And a recent store that is handed the pick keeps nothing of it.
    let mut recent = goto::Recent::new(&[], &[]);
    let before = recent.list().to_vec();
    if let Some(key) = row.entry.choice.key() {
        recent.touch(&key);
    }
    assert_eq!(recent.list(), before);
    assert!(recent.list().iter().all(|key| !key.contains("lockfile")));
}

#[test]
fn a_thread_that_is_gone_from_the_disk_has_no_row() {
    let mut gone = thread("t1", NOW, "T", &[(Who::Agent, "the lockfile is stale")]);
    Arc::get_mut(&mut gone).unwrap().file = PathBuf::from("/nonexistent/cursio/thread.jsonl");
    let one = one_with(vec![gone]);
    assert!(search(&[], &one, Narrow::All, "lockfile").is_empty());
}

#[test]
fn the_help_lists_the_prefix_and_the_chips_leave_it_out() {
    let rows = search(&[], &one_with(Vec::new()), Narrow::Help, "");
    let names: Vec<&str> = rows.iter().map(|row| row.entry.title.as_str()).collect();
    assert!(names.contains(&"Words in Threads"), "{names:?}");
    let words = rows.iter().find(|row| row.entry.title == "Words in Threads").unwrap();
    assert!(words.entry.detail.as_deref().is_some_and(|detail| detail.contains("said in Threads")), "{:?}", words.entry.detail);
    assert_eq!(rows.len(), Narrow::PREFIXED.len());
    assert!(!Narrow::Words.has_chip() && Narrow::Files.has_chip());
}

#[test]
fn what_is_said_when_there_is_nothing_to_list_tells_where_it_looked_and_what_to_try() {
    let off = Sources { no_words: "Searching the words of Threads is off.".to_string(), ..Sources::default() };
    let none = One { sources: off, recent: Vec::new() };
    assert_eq!(nothing_in_one(&none, Narrow::Words, "lockfile"), ("Searching the words of Threads is off.".to_string(), None));
    let one = one_with(vec![thread("t1", NOW, "T", &[(Who::Agent, "the lockfile is stale")]), thread("t2", NOW - 5, "U", &[(Who::You, "hello")])]);
    let (said, hint) = nothing_in_one(&one, Narrow::Words, "");
    assert_eq!(said, "2 Threads are looked through");
    assert_eq!(hint.as_deref(), Some("Type a few words"));
    assert_eq!(nothing_in_one(&one, Narrow::Words, "it").0, "Words of three letters or more");
    assert_eq!(nothing_in_one(&one, Narrow::Words, "zebrafish").0, "No Thread says these words");
    // The rest keep their own words.
    assert_eq!(nothing_in_one(&one, Narrow::All, "zebrafish").0, "Nothing matches");
    assert_eq!(nothing_in_one(&one, Narrow::Tabs, "zebrafish").0, "Nothing matches");
    // With nothing typed nothing was looked for: an empty list of agents and sessions says that there is none yet, not that nothing matches.
    assert_eq!(nothing_in_one(&one, Narrow::Agents, "").0, "No agents or sessions to show yet");
    assert_eq!(nothing_in_one(&one, Narrow::Agents, "zebrafish").0, "Nothing matches");
}

/// A Thread of the project `cwd` that says the sentence, last written to at `at`, as the index read it when its file had `stamp`.
fn written(id: &str, cwd: &str, at: u64, stamp: u64) -> Arc<Record> {
    Arc::new(Record {
        product: Product::Claude,
        id: id.to_string(),
        cwd: cwd.to_string(),
        title: format!("Thread {id}"),
        at,
        file: std::env::current_exe().unwrap(),
        len: 1,
        stamp,
        messages: vec![Said { who: Who::You, at: None, text: "please clear the cache before the release".into() }],
    })
}

/// The messages that say it in the Threads `records`, as the rows of the words have them.
fn said_in(records: Vec<Arc<Record>>) -> Vec<Choice> {
    search(&[], &one_with(records), Narrow::Words, "cache").iter().map(|row| row.entry.choice.clone()).collect()
}

/// The message of the Thread `id` among them.
fn of_thread(choices: &[Choice], id: &str) -> Choice {
    choices.iter().find(|choice| matches!(choice, Choice::Words(hit) if hit.id == id)).cloned().expect("the Thread says it")
}

#[test]
fn a_message_of_a_thread_that_was_written_to_is_the_same_row_and_the_alike_message_of_another_thread_is_not() {
    let before = said_in(vec![written("api", "/work/api", NOW, 1), written("web", "/work/web", NOW - 100, 1)]);
    let after = said_in(vec![written("api", "/work/api", NOW, 1), written("web", "/work/web", NOW - 100, 2)]);
    let (api, web) = (of_thread(&before, "api"), of_thread(&before, "web"));
    let (api_now, web_now) = (of_thread(&after, "api"), of_thread(&after, "web"));
    assert_ne!(web, web_now, "what the index read of the file of a Thread that was written to is not what it was, and so the hit is not");
    assert!(same_row(&web, &web_now), "it is the same message of the same Thread");
    assert!(same_row(&api, &api_now), "a Thread that was not written to is the same");
    assert!(!same_row(&web, &api_now) && !same_row(&api, &web_now), "the alike message of another Thread of another project is another row");
    // Whatever is not a message is the same row when it is equal.
    let tab = Choice::Tab(0);
    assert!(same_row(&tab, &tab.clone()) && !same_row(&tab, &Choice::Tab(1)) && !same_row(&tab, &web));
}

#[cfg(feature = "offscreen")]
mod window_tests {
    use super::*;
    use crate::testkit::steps::settle;
    use crate::theme::Appearance;
    use gpui_kit::{AnyWindowHandle, TestAppContext};
    use std::{cell::RefCell, rc::Rc};

    fn sources_of(records: Vec<Arc<Record>>) -> Sources {
        Sources { words: Some(Arc::new(Index::build(records))), ..Sources::default() }
    }

    /// The one search opened on what was said of the cache, over the Threads `records`.
    fn open_over(cx: &mut TestAppContext, records: Vec<Arc<Record>>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Palette>) {
        let guard = crate::probe::lock_window();
        let (handle, palette) = cx.update(|cx| {
            gpui_kit::init(cx);
            gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
                let go = Go { entries: vec![Entry::command(Command::NewTab)], sources: sources_of(records), recent: Vec::new(), query: "\"cache".to_string(), mono: "Menlo".into() };
                cx.new(|cx| Palette::new(go, Theme::new(Appearance::Dark), window, cx))
            })
            .expect("a window")
        });
        settle(cx, handle);
        (guard, handle, palette)
    }

    /// The Thread of the message that is lit.
    fn lit_thread(cx: &mut TestAppContext, palette: &Entity<Palette>) -> String {
        cx.update(|cx| {
            let palette = palette.read(cx);
            match palette.rows.get(palette.selected).map(|row| &row.entry.choice) {
                Some(Choice::Words(hit)) => hit.id.clone(),
                other => panic!("a message of a Thread is lit, and not {other:?}"),
            }
        })
    }

    /// The Threads that the search was asked to go to, as the window hears it.
    fn goes_to(cx: &mut TestAppContext, palette: &Entity<Palette>) -> (Rc<RefCell<Vec<String>>>, gpui_kit::Subscription) {
        let heard = Rc::new(RefCell::new(Vec::<String>::new()));
        let ears = heard.clone();
        let listening = cx.update(|cx| {
            cx.subscribe(palette, move |_, event: &PaletteEvent, _| {
                if let PaletteEvent::Run { choice: Choice::Words(hit), .. } = event {
                    ears.borrow_mut().push(hit.id.clone());
                }
            })
        });
        (heard, listening)
    }

    #[gpui_kit::test]
    fn the_message_that_a_hand_lit_stays_lit_when_the_threads_are_read_again_and_its_thread_was_written_to(cx: &mut TestAppContext) {
        let threads = |stamp_of_web: u64| vec![written("api", "/work/api", NOW, 1), written("web", "/work/web", NOW - 100, stamp_of_web)];
        let (_guard, handle, palette) = open_over(cx, threads(1));
        assert_eq!(lit_thread(cx, &palette), "api", "the newest message is the best row, and the light is on it of its own accord");
        // A hand puts the light on the alike message of the other project.
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.step(1, cx))).expect("the window is open");
        assert_eq!(lit_thread(cx, &palette), "web");
        // The Thread of the other project was written to and the Threads are read again, while another Thread is the newest still: the light stays on the message that was chosen.
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.set_sources(sources_of(threads(2)), cx))).expect("the window is open");
        assert_eq!(lit_thread(cx, &palette), "web", "the message that a hand lit is the one that stays lit, and the best row is not");
    }

    #[gpui_kit::test]
    fn a_message_that_was_pressed_is_the_chosen_one_though_no_hand_had_lit_it(cx: &mut TestAppContext) {
        let threads = |web_at: u64, stamp_of_api: u64| vec![written("api", "/work/api", NOW, stamp_of_api), written("web", "/work/web", web_at, 1)];
        let (_guard, handle, palette) = open_over(cx, threads(NOW - 100, 1));
        let (heard, _listening) = goes_to(cx, &palette);
        // Return on the message that the list lit of its own accord, the newest one.
        assert_eq!(lit_thread(cx, &palette), "api");
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.run_lit(false, false, window, cx))).expect("the window is open");
        settle(cx, handle);
        assert_eq!(heard.borrow().clone(), vec!["api".to_string()]);
        // The Threads are read again when the search is in front again: the Thread of the message was written to, and the Thread of the other project is the newest now. The message that was pressed stays lit.
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.set_sources(sources_of(threads(NOW + 100, 2)), cx))).expect("the window is open");
        assert_eq!(lit_thread(cx, &palette), "api", "the message that was pressed is the one that was chosen, and the newest message of another project is not");
    }

    #[gpui_kit::test]
    fn return_asks_for_the_message_that_was_chosen_when_it_is_gone_from_the_rows_and_for_the_row_that_is_lit_once_a_hand_moves_the_light(cx: &mut TestAppContext) {
        let api = || written("api", "/work/api", NOW, 1);
        let old = || written("old", "/work/old", NOW - 200, 1);
        let (_guard, handle, palette) = open_over(cx, vec![api(), written("web", "/work/web", NOW - 100, 1), old()]);
        let (heard, _listening) = goes_to(cx, &palette);
        // A hand puts the light on the message of the web project, and the Threads are read again with no Thread of that project in them.
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.step(1, cx))).expect("the window is open");
        assert_eq!(lit_thread(cx, &palette), "web");
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.set_sources(sources_of(vec![api(), old()]), cx))).expect("the window is open");
        assert_eq!(lit_thread(cx, &palette), "api", "the light is on the best row of what is left");
        // Return is the pick of the message that was chosen: the window is asked for that one, which it turns away, and for no other.
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.run_lit(false, false, window, cx))).expect("the window is open");
        settle(cx, handle);
        assert_eq!(heard.borrow().clone(), vec!["web".to_string()], "the message of the Thread that is gone, and not the one of the row that the light went to");
        // A hand moves the light: the row it is on is what is chosen now, and Return is the pick of it.
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.step(1, cx))).expect("the window is open");
        assert_eq!(lit_thread(cx, &palette), "old");
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.run_lit(false, false, window, cx))).expect("the window is open");
        settle(cx, handle);
        assert_eq!(heard.borrow().clone(), vec!["web".to_string(), "old".to_string()]);
    }

    #[gpui_kit::test]
    fn return_asks_for_the_message_that_was_chosen_when_its_thread_lost_its_file_as_the_list_was_made_again_with_the_threads_that_were_there(cx: &mut TestAppContext) {
        // A hit is only listed while the file of its Thread is there, so a Thread whose file is taken away has no message among the rows that are made again, though the Threads are the very ones
        // that were read (`set_entries`), and before any Threads are read again (`set_sources`).
        let folder = crate::testkit::scratch::dir("palette-words-gone");
        let file = folder.join("web-thread.jsonl");
        std::fs::write(&file, "{}\n").expect("the file is written");
        let api = || written("api", "/work/api", NOW, 1);
        let mut web = written("web", "/work/web", NOW - 100, 1);
        Arc::get_mut(&mut web).expect("a record that nothing else holds").file = file.clone();
        let (_guard, handle, palette) = open_over(cx, vec![api(), web]);
        let (heard, _listening) = goes_to(cx, &palette);
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.step(1, cx))).expect("the window is open");
        assert_eq!(lit_thread(cx, &palette), "web");
        std::fs::remove_file(&file).expect("the file is taken away");
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.set_entries(vec![Entry::command(Command::NewTab)], cx))).expect("the window is open");
        assert_eq!(lit_thread(cx, &palette), "api", "the light is on the best row of what is left");
        // The Threads are read again, with no Thread of the web project in them: the message that was chosen is still the one that is asked for.
        cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.set_sources(sources_of(vec![api()]), cx))).expect("the window is open");
        assert_eq!(lit_thread(cx, &palette), "api");
        cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.run_lit(false, false, window, cx))).expect("the window is open");
        settle(cx, handle);
        assert_eq!(heard.borrow().clone(), vec!["web".to_string()], "the message of the Thread that has no file, and not the one of the row that the light went to");
    }
}

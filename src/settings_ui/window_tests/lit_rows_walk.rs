//! Every row that the search can find, gone to (fix118 s2): the title of each row of each page is typed, the hit is pressed, the page is let settle
//! (two frames to be taken to the row, the arrival of the card), and the light that the search puts on the row it went to is looked for: it must be in
//! the page's window, in a window of 900 by 700 and in a narrow one of 520 by 560, on the general page and where `This project` is chosen, with the
//! computers and the other rows that only a rich file has. A row that is taller than the window is in sight from its top.

use super::*;
use std::path::PathBuf;
use std::time::Duration;

pub(super) const WIDE: (f32, f32) = (900.0, 700.0);
pub(super) const NARROW: (f32, f32) = (520.0, 560.0);

/// What became of one row.
#[derive(Debug, PartialEq)]
enum Fate {
    /// The light is in the page's window.
    Seen,
    /// The light is drawn, and the page's window does not show it (where both stand).
    Under(String),
    /// The page was opened, and no light was drawn on it: the row is not on the page that its entry says, or the page lights nothing.
    NotLit,
    /// The title that is typed does not find its own row.
    NoHit,
}

/// The rows of a walk and what became of each, as lines: `page/title: why`.
#[derive(Default)]
pub(super) struct Walk {
    pub(super) rows: usize,
    pub(super) seen: usize,
    pub(super) failed: Vec<String>,
}

/// A file that has what a plain one does not: the rows of the switched-on notifications, voice and region, an automation, and a computer.
pub(super) fn rich() -> Config {
    Config::parse(
        "[voice]\nenabled = true\n[region]\nenabled = true\n[notifications]\nenabled = true\n\
         [[schedule]]\nname = \"Morning triage\"\nwhen = \"daily 09:00\"\ncommand = \"echo ok\"\n\
         [[machine]]\nname = \"DevBox\"\nhost = \"me@devbox\"\n",
    )
    .expect("a valid file")
}

/// Where the search put the page, from what the frame drew: in the window, or for a row that is taller than the window, from its top.
fn fate_of(boxes: &Drawn) -> Fate {
    let body = boxes.at("settings-body");
    let Some(lit) = boxes.0.get("settings-lit").copied() else { return Fate::NotLit };
    let seen = if lit.h > body.h { lit.y >= body.y - 0.5 && lit.y < body.bottom() } else { lit.y >= body.y - 0.5 && lit.bottom() <= body.bottom() + 0.5 };
    if seen { Fate::Seen } else { Fate::Under(format!("light {lit:?}, window {body:?}")) }
}

/// The walk looks for the programs of the agents in a folder of its own and in none of the computer's: it is about where the rows are, and a window is drawn for each of them a few times. Every
/// draw of the Agents and Tools pages asks where thirty programs are, which in a test (it has no table of what was found, as the app has) is a look in every folder of the PATH for each name
/// with each ending of `PATHEXT`: twelve opens of a file for each folder and each name on a Windows PC (`programs_first::alone`).
fn alone() -> crate::testkit::programs_first::Alone {
    crate::testkit::programs_first::alone()
}

/// A window of this size on the page that the walk starts from, with the project chosen when the walk is of `This project`.
pub(super) fn start(cx: &mut TestAppContext, config: &Config, size: (f32, f32), project: bool) -> (WindowGuard, AnyWindowHandle, Entity<SettingsView>) {
    let guard = lock_window();
    let (handle, view) = open(cx, config, size, project);
    (guard, handle, view)
}

/// `start` for a walk that holds the lock of the windows already and goes to one row after another under it, a fresh window for each. A walk that took the lock again at each row stood behind
/// every other window test of the process each time, and in a run of the whole crate its 600 s of wall time (`testkit::wall`) were gone before it was done, though a stripe of it takes
/// seconds alone (b1930): the lock is taken once for a walk, and a walk is only as long as its own work.
fn open(cx: &mut TestAppContext, config: &Config, size: (f32, f32), project: bool) -> (AnyWindowHandle, Entity<SettingsView>) {
    let (handle, view) = settings_window_held(cx, Page::Appearance, config);
    // The page of an agent has its frames only for an agent that is here, read from files that are there: a computer that has none of the nine
    // drew no `What it has`, `Sessions`, `How it starts` or `Cursio in the agent`, so the nine stand in, ready, over a home of the test's own.
    super::agent_list::put_in(cx, handle, &view, super::agent_page::nine(&[]), &super::agent_list::home_of("lit-rows-walk"));
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(size.0), px(size.1)));
        window.bounds_changed(cx);
        view.update(cx, |view, cx| {
            if project {
                view.set_project(Some((PathBuf::from("/walk/project"), "project".to_string())), cx);
                view.choose_scope(project_scope::Scope::This, cx);
            }
        });
    })
    .expect("the window is open");
    (handle, view)
}

/// Every title that the search lists, once, as it lists them (the first page that says a title keeps it): the page, the title and the group. The lock of the windows is the caller's.
fn every_row(cx: &mut TestAppContext, config: &Config, project: bool) -> Vec<(Page, &'static str, Option<&'static str>)> {
    let (handle, view) = open(cx, config, WIDE, project);
    let mut rows: Vec<(Page, &'static str, Option<&'static str>)> = Vec::new();
    let mut known: Vec<&'static str> = Vec::new();
    cx.update(|cx| {
        // The plans are in the card of each agent and on the page of the agents: the page of them and the Accounts page are no entry of the search, so the rows they held are the ones that the page of the agents lists.
        for page in Page::ALL.into_iter().filter(|page| agent_card::landing(*page) == *page) {
            let listed = view.read(cx).searchable_of(page);
            for (title, _, _, group) in &listed {
                if known.contains(title) {
                    continue;
                }
                known.push(*title);
                // A title that one page lists twice is one word for two rows (`Quick entry` is the key from any app and the key of the command in
                // Cursio, since the two were told apart by a capital only): the search lights both and `settings-lit` names the lower one, which the
                // page does not scroll to. The walk names a row by its title alone, so it does not go to a title that is not one row's.
                if listed.iter().filter(|(other, ..)| other == title).count() == 1 {
                    rows.push((page, *title, *group));
                }
            }
        }
    });
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    rows
}

/// What was typed, and the hit of `page` and `title` pressed, in a fresh window: the page settled and drawn. The lock of the windows is the caller's.
fn type_and_press(cx: &mut TestAppContext, config: &Config, size: (f32, f32), project: bool, typed: &str, (page, title): (Page, &'static str)) -> Fate {
    let (handle, view) = open(cx, config, size, project);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.search.update(cx, |field, cx| field.clear(window, cx));
            view.type_search(typed, window, cx);
        });
        window.render_frame(cx);
    })
    .expect("the window is open");
    let shown = cx.update(|cx| view.read(cx).results_shown.clone());
    let fate = match shown.iter().position(|(on, name, _)| *on == page && *name == title) {
        None => Fate::NoHit,
        Some(at) => {
            cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
            drawn(cx, handle);
            crate::widgets::advance_clock(Duration::from_millis(500));
            fate_of(&drawn(cx, handle))
        }
    };
    cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
    fate
}

/// Which of the rows a walk goes to.
#[derive(Clone, Copy)]
pub(super) enum Which<'a> {
    /// The rows of these pages.
    Pages(&'a [Page]),
    /// Every `of`th row from the `k`th (`Stripe(k, of)`): the stripes `0` to `of - 1` hold every row once, whatever pages are added, and each of them is
    /// short, so that no test of the walk runs for long where the machine is loaded (the whole walk of one size took 25 s alone and over a minute in the group).
    Stripe(usize, usize),
}

/// The rows that `which` names, each typed by its title and gone to in a window of this size. The lock of the windows is taken once, for the whole walk (`open`).
pub(super) fn walk(cx: &mut TestAppContext, config: &Config, size: (f32, f32), project: bool, which: Which) -> Walk {
    let _guard = lock_window();
    let _alone = alone();
    let mut walk = Walk::default();
    for (at, (page, title, _)) in every_row(cx, config, project).into_iter().enumerate() {
        let wanted = match which {
            Which::Pages(pages) => pages.contains(&page),
            Which::Stripe(k, of) => at % of == k,
        };
        if !wanted {
            continue;
        }
        // A family of commands (`Go to tab 1` to `9`, the four ways to move a pane ...) is ONE result of a search, under its name, and a press on it goes to the first command (`keyboard_page`): the first
        // is typed and its family is what is pressed, and the others cannot be found one by one, so they are not walked.
        let shown = match (page == Page::Shortcuts).then(|| crate::settings_ui::keyboard_page::family_of_title(title)).flatten() {
            Some((label, true)) => label,
            Some((_, false)) => continue,
            None => title,
        };
        walk.rows += 1;
        match type_and_press(cx, config, size, project, title, (page, shown)) {
            Fate::Seen => walk.seen += 1,
            other => walk.failed.push(format!("{}/{title}: {other:?}", page.name())),
        }
    }
    walk
}

/// A walk that must come to nothing out of sight, said with its counts (a run with `--nocapture` shows them).
fn all_seen(walk: &Walk, what: &str) {
    eprintln!("{what}: {} rows, {} in sight, {} not", walk.rows, walk.seen, walk.failed.len());
    assert!(walk.rows > 0, "{what}: the walk found no row");
    assert!(walk.failed.is_empty(), "{what}: {} of {} rows are not in sight:\n{}", walk.failed.len(), walk.rows, walk.failed.join("\n"));
}

/// How many stripes the walk of every row is cut into: a stripe holds the lock of the windows for as long as it walks (`walk`), so the shorter it is the sooner the other window tests of
/// a run of the whole crate have the lock again (b1930: a third of the rows took about a minute on a Windows laptop, a sixth about half of that).
const STRIPES: usize = 6;

fn stripe(cx: &mut TestAppContext, size: (f32, f32), k: usize, what: &str) {
    all_seen(&walk(cx, &Config::default(), size, false, Which::Stripe(k, STRIPES)), &format!("{what}, stripe {} of {STRIPES}", k + 1));
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_a_window_of_900_by_700_first_stripe(cx: &mut TestAppContext) {
    stripe(cx, WIDE, 0, "every page at 900 x 700");
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_a_window_of_900_by_700_second_stripe(cx: &mut TestAppContext) {
    stripe(cx, WIDE, 1, "every page at 900 x 700");
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_a_window_of_900_by_700_third_stripe(cx: &mut TestAppContext) {
    stripe(cx, WIDE, 2, "every page at 900 x 700");
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_a_window_of_900_by_700_fourth_stripe(cx: &mut TestAppContext) {
    stripe(cx, WIDE, 3, "every page at 900 x 700");
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_a_window_of_900_by_700_fifth_stripe(cx: &mut TestAppContext) {
    stripe(cx, WIDE, 4, "every page at 900 x 700");
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_a_window_of_900_by_700_sixth_stripe(cx: &mut TestAppContext) {
    stripe(cx, WIDE, 5, "every page at 900 x 700");
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_the_narrow_form_of_520_by_560_first_stripe(cx: &mut TestAppContext) {
    stripe(cx, NARROW, 0, "every page at 520 x 560");
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_the_narrow_form_of_520_by_560_second_stripe(cx: &mut TestAppContext) {
    stripe(cx, NARROW, 1, "every page at 520 x 560");
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_the_narrow_form_of_520_by_560_third_stripe(cx: &mut TestAppContext) {
    stripe(cx, NARROW, 2, "every page at 520 x 560");
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_the_narrow_form_of_520_by_560_fourth_stripe(cx: &mut TestAppContext) {
    stripe(cx, NARROW, 3, "every page at 520 x 560");
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_the_narrow_form_of_520_by_560_fifth_stripe(cx: &mut TestAppContext) {
    stripe(cx, NARROW, 4, "every page at 520 x 560");
}

#[gpui_kit::test]
fn every_row_the_search_can_find_is_in_sight_when_it_is_gone_to_in_the_narrow_form_of_520_by_560_sixth_stripe(cx: &mut TestAppContext) {
    stripe(cx, NARROW, 5, "every page at 520 x 560");
}

#[gpui_kit::test]
fn the_search_lists_a_row_for_every_stripe_to_walk_and_a_hundred_and_fifty_or_more_of_them(cx: &mut TestAppContext) {
    // The stripes are every sixth row of this list: 199 rows at the time of the test. A list that shrinks to a few would walk nothing.
    let _guard = lock_window();
    let _alone = alone();
    let rows = every_row(cx, &Config::default(), false);
    assert!(rows.len() > 150, "the search lists every page's rows: {}", rows.len());
    assert!(rows.len() >= STRIPES * 3, "{}", rows.len());
}

/// The pages whose rows a file changes: what is switched on (notifications, voice, region), the automations, the computers, and where a project
/// says its own. The rows of the other pages are the same in every file.
const RICH_PAGES: [Page; 6] = [Page::Notifications, Page::Dictation, Page::Schedules, Page::Computers, Page::Agents, Page::Tools];

#[gpui_kit::test]
fn the_rows_that_a_rich_file_has_are_in_sight_too_at_both_sizes(cx: &mut TestAppContext) {
    for (name, size) in [("900 x 700", WIDE), ("520 x 560", NARROW)] {
        all_seen(&walk(cx, &rich(), size, false, Which::Pages(&RICH_PAGES)), &format!("a rich file at {name}"));
    }
}

#[gpui_kit::test]
fn the_rows_of_the_pages_that_a_project_can_differ_on_are_in_sight_where_this_project_is_chosen_at_both_sizes(cx: &mut TestAppContext) {
    for (name, size) in [("900 x 700", WIDE), ("520 x 560", NARROW)] {
        // (The choice is a strip of 32 points over the page: the page starts lower, and the body is shorter by as much.)
        let walk = walk(cx, &rich(), size, true, Which::Pages(&[Page::Notifications, Page::Agents, Page::Tools]));
        all_seen(&walk, &format!("This project at {name}"));
        assert!(walk.rows >= 30, "the three pages have their rows: {}", walk.rows);
    }
}

#[gpui_kit::test]
fn a_word_that_finds_what_is_behind_a_computers_row_goes_to_the_list_of_computers_with_the_first_one_open_and_in_sight(cx: &mut TestAppContext) {
    let mut failed = Vec::new();
    let mut tried = 0;
    // One hold of the lock for all the words, a fresh window for each (`open`).
    let _guard = lock_window();
    let _alone = alone();
    for size in [WIDE, NARROW] {
        for word in page_words::BEHIND_A_COMPUTER_ROW.split(' ').filter(|word| word.chars().count() >= 3) {
            let (handle, view) = open(cx, &rich(), size, false);
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.search.update(cx, |field, cx| field.clear(window, cx));
                    view.type_search(word, window, cx);
                });
                window.render_frame(cx);
            })
            .expect("the window is open");
            let shown = cx.update(|cx| view.read(cx).results_shown.clone());
            let Some(at) = shown.iter().position(|(page, title, _)| *page == Page::Computers && *title == "Your computers") else { continue };
            tried += 1;
            cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.open_result(at, window, cx))).expect("the window is open");
            drawn(cx, handle);
            crate::widgets::advance_clock(Duration::from_millis(500));
            let boxes = drawn(cx, handle);
            let body = boxes.at("settings-body");
            let (fate, first) = (fate_of(&boxes), boxes.0.get("machine-row-0").copied());
            let first_seen = first.is_some_and(|row| row.y >= body.y - 0.5 && row.bottom() <= body.bottom() + 0.5);
            if fate != Fate::Seen || !first_seen {
                failed.push(format!("{word:?} at {size:?}: {fate:?}, the first computer's line {first:?} in {body:?}"));
            }
            cx.update_window(handle, |_, window, _| window.remove_window()).expect("the window is open");
        }
    }
    eprintln!("a word behind a computer's row: {tried} presses, {} not in sight", failed.len());
    assert!(tried >= 4, "the words find the list of computers: {tried}");
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

#[gpui_kit::test]
fn the_walk_sees_rows_under_the_fold_where_the_page_goes_to_the_head_of_the_group_alone(cx: &mut TestAppContext) {
    // What the walk is able to find, and what the fault was: the Agents page, whose group More is longer than the window at both sizes.
    let _old = crate::settings_ui::lit_row::old_way();
    for size in [WIDE, NARROW] {
        let walk = walk(cx, &Config::default(), size, false, Which::Pages(&[Page::Agents]));
        eprintln!("the old way, Agents at {size:?}: {} rows, {} in sight, {} not", walk.rows, walk.seen, walk.failed.len());
        // Mended to the new fact: More begins with the part of the helpers now, so the row of what a Thread shows is no longer the first that is under the fold; a row of the page that is, is as good a proof.
        assert!(walk.failed.iter().any(|line| line.starts_with("agents/") && line.contains(": Under(")), "{size:?}: {:?}", walk.failed);
        // Mended to the NEW fact (the tabs of the Agents page): the rows of the Thread and of Workers & access stand in groups that fit the window, so the rows that the old way leaves out of sight are the
        // frames of the card of an agent (Allowed, Files, Program and models), three where five were.
        assert!(walk.failed.len() >= 3, "{size:?}: the rows of More are out of sight, and not one of them alone: {:?}", walk.failed);
    }
}

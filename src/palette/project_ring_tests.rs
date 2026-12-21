//! The Project chip of the one search stays on the folder it was turned to when the look that offers the projects is made again and writes that folder another way. The look offers a project as the
//! Thread wrote its folder or as the window lists it, so a folder that was turned to under one spelling has to be found under the other in the ring of the chip: off, and then each project that is
//! offered. On Windows `C:\Work\Api`, `c:/work/api/` and `\\?\C:\Work\Api` are one folder, and so are the capitals and the long form of a share; a Unix tells every spelling apart, and what each test says of
//! it is said beside. Every name here is made up: no folder or share is looked at, the words of the paths are all that is asked.

use super::filters::{self, Chip, Offered};
use crate::session_index::{Archive, Facets, Narrowing, Period, Scope, Who};
use crate::sessions::Product;
use std::path::{Path, PathBuf};

/// A folder as a person on Windows writes it: a drive, spaces, an apostrophe, an ampersand and Cyrillic letters.
const FOLDER: &str = r"C:\Work\Мой проект & Co's app";
/// A folder of another drive, and a folder of a share.
const ARCHIVE: &str = r"D:\Archive\Old App";
const SHARE: &str = r"\\host\share\team";

/// Two folders that no pair of the table below is made of.
const ELSEWHERE_A: &str = r"E:\Elsewhere\One";
const ELSEWHERE_B: &str = r"E:\Elsewhere\Two";

/// Pairs of folders and whether Windows takes them for one place: the capitals, the slash, a separator at the end, the long prefix and all of them at once; the long form and the capitals of a share and
/// of its root, and the root of a drive. Then the folders that are other places on every system: a name that only begins as the other does, a folder inside it and the one above, another drive, a share that
/// is not the folder, another share or host, the root of a share and a folder in it, and the root of a drive against the folder that the drive is at.
const PAIRS: &[(&str, &str, bool)] = &[
    (r"C:\Work\Api", r"c:\work\api", true),
    (r"C:\Work\Api", "C:/Work/Api", true),
    (r"C:\Work\Api", r"C:\Work\Api\", true),
    (r"C:\Work\Api", r"\\?\C:\Work\Api", true),
    (r"\\?\c:\WORK\api\", "C:/Work/Api", true),
    (r"\\Host\Share\Team", "//host/share/team/", true),
    (r"\\host\share\team", r"\\?\UNC\host\share\team", true),
    (r"\\host\share", r"\\HOST\SHARE\", true),
    (r"\\host\share", r"\\?\UNC\host\share", true),
    (r"C:\", "c:/", true),
    (r"C:\", r"\\?\C:\", true),
    (r"C:\Work\Api", r"C:\Work\Api2", false),
    (r"C:\Work\Api", r"C:\Work\Api-old", false),
    (r"C:\Work\Api", r"C:\Work\Ap", false),
    (r"C:\Work\Api", r"C:\Work\Api\sub", false),
    (r"C:\Work\Api", r"C:\Work", false),
    (r"C:\Work\Api", r"D:\Work\Api", false),
    (r"C:\Work\Api", r"\\host\Work\Api", false),
    (r"C:\", "C:", false),
    (r"C:\", r"D:\", false),
    (r"\\host\share1\team", r"\\host\share2\team", false),
    (r"\\host1\share\team", r"\\host2\share\team", false),
    (r"\\host\share", r"\\host\share\team", false),
    (r"\\host\share", r"C:\share", false),
];

fn path(text: &str) -> PathBuf {
    PathBuf::from(text)
}

fn at(text: &str) -> Option<PathBuf> {
    Some(path(text))
}

/// What the look offers to turn the Project chip to, in this order, with the two agents that the other chips are turned through.
fn offering(projects: &[&str]) -> Offered {
    Offered { projects: projects.iter().copied().map(path).collect(), agents: vec![Product::Codex, Product::Claude] }
}

/// What the Project chip is turned to from `kept` (off where it is none), a step forward or back.
fn turned(kept: Option<&str>, offered: &Offered, forward: bool) -> Option<PathBuf> {
    let mut narrowing = Narrowing { project: kept.map(path), ..Narrowing::default() };
    filters::turn(&mut narrowing, Chip::Project, forward, offered);
    narrowing.project
}

/// What `steps` presses in one direction, one after the other, turn the chip to.
fn walked(kept: &str, offered: &Offered, forward: bool, steps: usize) -> Vec<Option<PathBuf>> {
    let mut narrowing = Narrowing { project: at(kept), ..Narrowing::default() };
    let mut seen = Vec::new();
    for _ in 0..steps {
        filters::turn(&mut narrowing, Chip::Project, forward, offered);
        seen.push(narrowing.project.clone());
    }
    seen
}

/// Whether the system takes two folders as given for one place, as the lists of the window ask it (`os_fs::same_place`).
fn one_place(one: &Path, other: &Option<PathBuf>) -> bool {
    other.as_deref().is_some_and(|other| crate::os_fs::same_place(one, other))
}

/// Whether the ring of the chip finds `kept` in the list that was offered: on Windows when the table says that the two are one place, on a Unix when the two are equal as they were written.
fn held(kept: &str, offered_as: &str, windows_says: bool) -> bool {
    if cfg!(windows) { windows_says } else { Path::new(kept) == Path::new(offered_as) }
}

/// Each other way that the system or an agent writes the folder `folder` (of a drive, or of a share): in small letters and in capitals, with `/` for `\`, with a separator at the end, with the long
/// prefix and, for a drive, with the letter small.
fn spellings(folder: &str) -> Vec<String> {
    let slashed = folder.replace('\\', "/");
    let mut all = vec![folder.to_lowercase(), folder.to_uppercase(), slashed.clone(), format!(r"{folder}\"), format!("{slashed}/")];
    match folder.strip_prefix(r"\\") {
        Some(share) => all.push(format!(r"\\?\UNC\{share}")),
        None => all.extend([format!(r"\\?\{folder}"), folder.replacen("C:", "c:", 1)]),
    }
    all
}

#[test]
fn a_project_that_is_offered_as_it_was_written_goes_round_with_the_list_in_whatever_order_the_look_gives_it() {
    let (api, web, docs) = ("/work/api", "/work/web", "/work/docs");
    let listed = offering(&[api, web, docs]);
    for (kept, forward, back) in [(Some(api), at(web), None), (Some(web), at(docs), at(api)), (Some(docs), None, at(web)), (None, at(api), at(docs))] {
        assert_eq!(turned(kept, &listed, true), forward, "{kept:?} a step forward");
        assert_eq!(turned(kept, &listed, false), back, "{kept:?} a step back");
    }
    // The look is made again and the most Threads are in another project: the chip goes on from its own folder, and not from the place that the folder had in the list.
    let again = offering(&[docs, api, web]);
    assert_eq!((turned(Some(web), &again, true), turned(Some(web), &again, false)), (None, at(api)));
    assert_eq!((turned(Some(api), &again, true), turned(Some(api), &again, false)), (at(web), at(docs)));
    assert_eq!((turned(None, &again, true), turned(None, &again, false)), (at(docs), at(web)));
}

#[test]
fn a_project_that_nothing_offers_stands_first_after_off_and_a_step_either_way_leaves_it() {
    let offered = offering(&["/work/api", "/work/web"]);
    assert_eq!(turned(Some("/work/gone"), &offered, true), at("/work/api"));
    assert_eq!(turned(Some("/work/gone"), &offered, false), None);
    // Nothing is offered at all: the only stop besides the folder is off.
    let nothing = offering(&[]);
    assert_eq!((turned(Some("/work/gone"), &nothing, true), turned(Some("/work/gone"), &nothing, false)), (None, None));
    assert_eq!(turned(None, &nothing, true), None);
}

#[test]
fn folders_with_alike_names_are_other_projects_and_none_of_them_is_the_one_that_was_turned_to() {
    let offered = offering(&["/work/api2", "/work/api-old", "/work/ap", "/work/api/sub", "/work"]);
    assert_eq!(turned(Some("/work/api"), &offered, true), at("/work/api2"), "it stands first after off: none of these is it");
    assert_eq!(turned(Some("/work/api"), &offered, false), None);
}

#[test]
fn capitals_tell_two_folders_apart_on_a_unix_and_do_not_on_windows() {
    let offered = offering(&["/work/web", "/work/api", "/work/docs"]);
    if cfg!(windows) {
        assert_eq!(turned(Some("/work/Api"), &offered, true), at("/work/docs"), "`/work/Api` is the folder that `/work/api` is: the chip stands where that one stands");
        assert_eq!(turned(Some("/work/Api"), &offered, false), at("/work/web"));
    } else {
        assert_eq!(turned(Some("/work/Api"), &offered, true), at("/work/web"), "another folder: it stands first after off, as it always did");
        assert_eq!(turned(Some("/work/Api"), &offered, false), None);
    }
}

#[test]
fn a_folder_written_another_way_is_found_in_the_ring_where_windows_says_it_is_the_same_place_and_not_where_it_is_another() {
    for &(one, other, windows_says) in PAIRS {
        for (kept, offered_as) in [(one, other), (other, one)] {
            let offered = offering(&[ELSEWHERE_A, offered_as, ELSEWHERE_B]);
            let (forward, back) = (turned(Some(kept), &offered, true), turned(Some(kept), &offered, false));
            if held(kept, offered_as, windows_says) {
                assert_eq!((forward, back), (at(ELSEWHERE_B), at(ELSEWHERE_A)), "{kept} is the folder {offered_as} is: the chip goes on from where that one stands");
            } else {
                assert_eq!((forward, back), (at(ELSEWHERE_A), None), "{kept} is no folder of the list ({offered_as} is another): it stands first after off");
            }
        }
    }
}

#[test]
fn from_any_spelling_of_the_folder_a_round_of_presses_visits_each_project_once_ends_in_off_and_no_press_stays_on_the_folder() {
    let places = [FOLDER, ARCHIVE, SHARE];
    let offered = offering(&places);
    let round = places.len() + 1;
    for (place, &name) in places.iter().enumerate() {
        for kept in std::iter::once(name.to_string()).chain(spellings(name)) {
            if held(&kept, name, true) {
                let ahead: Vec<Option<PathBuf>> = places[place + 1..].iter().copied().map(at).chain([None]).chain(places[..=place].iter().copied().map(at)).collect();
                let behind: Vec<Option<PathBuf>> = places[..place].iter().rev().copied().map(at).chain([None]).chain(places[place..].iter().rev().copied().map(at)).collect();
                assert_eq!(walked(&kept, &offered, true, round), ahead, "{kept} forward: the projects after it, off, and then it again as it is offered");
                assert_eq!(walked(&kept, &offered, false, round), behind, "{kept} back: the projects before it, off, and then it again as it is offered");
            } else {
                // Another folder to a Unix: it stands first after off, and a round of presses is the list and off.
                let all: Vec<Option<PathBuf>> = places.iter().copied().map(at).chain([None]).collect();
                let all_back: Vec<Option<PathBuf>> = [None].into_iter().chain(places.iter().rev().copied().map(at)).collect();
                assert_eq!(walked(&kept, &offered, true, round), all, "{kept} forward");
                assert_eq!(walked(&kept, &offered, false, round), all_back, "{kept} back");
            }
            for forward in [true, false] {
                let after = turned(Some(&kept), &offered, forward);
                assert!(!one_place(Path::new(&kept), &after), "{kept}: a press must not end on the folder it began on ({after:?})");
            }
        }
    }
}

#[test]
fn the_projects_the_window_lists_stand_in_where_the_look_found_none_and_a_project_turned_to_before_is_one_of_them_under_another_spelling() {
    let (api_listed, web_listed) = (r"C:\Work\Api", r"C:\Work\Web");
    let scope = Scope { projects: vec![(path(api_listed), vec![path(api_listed)]), (path(web_listed), vec![path(web_listed)])], ..Scope::default() };
    // The look found the Threads that say the words: the projects come from them, as each Thread wrote its folder.
    let (api_said, web_said) = ("c:/work/api", r"\\?\C:\Work\Web");
    let found = Facets { projects: vec![(path(api_said), 3), (path(web_said), 1)], agents: Vec::new() };
    let said = Offered::of(&found, Some(&scope));
    assert_eq!(said.projects, [path(api_said), path(web_said)], "what the look found, and not what the window lists");
    let mut narrowing = Narrowing::default();
    filters::turn(&mut narrowing, Chip::Project, true, &said);
    assert_eq!(narrowing.project, at(api_said));
    // The words are taken away: the look finds nothing, and the chip is offered what the window lists.
    let listed = Offered::of(&Facets::default(), Some(&scope));
    assert_eq!(listed.projects, [path(api_listed), path(web_listed)]);
    let mut forward = narrowing.clone();
    let mut back = narrowing;
    filters::turn(&mut forward, Chip::Project, true, &listed);
    filters::turn(&mut back, Chip::Project, false, &listed);
    if cfg!(windows) {
        assert_eq!((forward.project, back.project), (at(web_listed), None), "`c:/work/api` is the project `C:\\Work\\Api`: the next is the other project, and the one before is off");
    } else {
        assert_eq!((forward.project, back.project), (at(api_listed), None), "two folders to a Unix: the one that was turned to stands first after off");
    }
}

#[test]
fn a_folder_that_nothing_offered_and_that_the_look_offers_again_under_another_spelling_is_not_a_stop_of_its_own() {
    let (gone, again) = (r"C:\Work\Gone", "c:/work/gone");
    let (api, web) = (r"C:\Work\Api", r"C:\Work\Web");
    let missing = offering(&[api, web]);
    assert_eq!((turned(Some(gone), &missing, true), turned(Some(gone), &missing, false)), (at(api), None), "nothing offers it: it stands first after off");
    let back = offering(&[api, again, web]);
    if cfg!(windows) {
        assert_eq!((turned(Some(gone), &back, true), turned(Some(gone), &back, false)), (at(web), at(api)), "the folder is offered again: the chip is where it stands, and no stop is made twice");
    } else {
        assert_eq!((turned(Some(gone), &back, true), turned(Some(gone), &back, false)), (at(api), None), "two folders to a Unix");
    }
}

#[test]
fn a_step_of_the_project_leaves_the_other_chips_as_they_are_and_a_step_of_theirs_leaves_the_project_as_it_was_written() {
    let offered = Offered { projects: vec![path(r"C:\Work\Api"), path(r"C:\Work\Web")], agents: vec![Product::Codex, Product::Claude] };
    let on = Narrowing { project: at(r"c:\work\api"), agent: Some(Product::Claude), author: Some(Who::You), period: Period::Week, archive: Archive::Hidden };
    for forward in [true, false] {
        let mut project = on.clone();
        filters::turn(&mut project, Chip::Project, forward, &offered);
        assert_eq!((project.agent, project.author, project.period, project.archive), (on.agent, on.author, on.period, on.archive), "the project turned {forward}");
        for chip in [Chip::Agent, Chip::Author, Chip::Period, Chip::Archive] {
            let mut other = on.clone();
            filters::turn(&mut other, chip, forward, &offered);
            assert_eq!(other.project, on.project, "{chip:?} turned {forward}: the project is not made over in the look's spelling");
        }
    }
    // The agent and the author go round as they did, whichever project is on and however it is written.
    for project in [None, at(r"C:\Work\Api"), at(r"c:\work\api"), at("/work/gone")] {
        let mut narrowing = Narrowing { project, ..Narrowing::default() };
        let (mut agents, mut authors) = (Vec::new(), Vec::new());
        for _ in 0..3 {
            filters::turn(&mut narrowing, Chip::Agent, true, &offered);
            agents.push(narrowing.agent);
            filters::turn(&mut narrowing, Chip::Author, true, &offered);
            authors.push(narrowing.author);
        }
        assert_eq!(agents, [Some(Product::Codex), Some(Product::Claude), None]);
        assert_eq!(authors, [Some(Who::You), Some(Who::Agent), None]);
    }
}

// A folder that the window holds two ways, and another folder beside it. The window's list is its projects, then the root of each tab, then the folder of each pane, as the shell of the pane wrote it, and it drops only
// the folders that are the very same path (`Workspace::scope_projects`): `Path` takes `C:/Work/Api/` for `C:\Work\Api` and does not take `c:\work\api` or `\\?\C:\Work\Api` for it, so a project that is listed and a pane
// that works in it can be two roots of one place. The chip is offered what the window lists where the look found nothing.

/// One folder as the window lists it, as the shell of one pane wrote it in small letters and in the long form that a canonical path has: three ways of one place on Windows, and three folders to a Unix.
const LISTED: &str = r"C:\Work\Api";
const SHELL: &str = r"c:\work\api";
const LONG: &str = r"\\?\C:\Work\Api";

/// The scope of a window that lists these folders as its projects, in this order (`Workspace::words_scope`): each is the one place of its project.
fn window_of(folders: &[&str]) -> Scope {
    Scope { projects: folders.iter().map(|folder| (path(folder), vec![path(folder)])).collect(), ..Scope::default() }
}

/// What `steps` presses in one direction turn the chip to, from off.
fn pressed(offered: &Offered, forward: bool, steps: usize) -> Vec<Option<PathBuf>> {
    let mut narrowing = Narrowing::default();
    (0..steps)
        .map(|_| {
            filters::turn(&mut narrowing, Chip::Project, forward, offered);
            narrowing.project.clone()
        })
        .collect()
}

/// A round of presses from off, forward and back: each stop once, and then off.
fn round_of(stops: &[PathBuf]) -> (Vec<Option<PathBuf>>, Vec<Option<PathBuf>>) {
    let forward = stops.iter().cloned().map(Some).chain([None]).collect();
    let back = stops.iter().rev().cloned().map(Some).chain([None]).collect();
    (forward, back)
}

/// A round of presses forward from the stop `at` of a ring of `stops`: the stops after it, off, and then it and the ones before it again.
fn ahead_of(stops: &[PathBuf], at: usize) -> Vec<Option<PathBuf>> {
    stops[at + 1..].iter().cloned().map(Some).chain([None]).chain(stops[..=at].iter().cloned().map(Some)).collect()
}

/// The same pressed the other way: the stops before it, off, and then it and the ones after it.
fn behind_of(stops: &[PathBuf], at: usize) -> Vec<Option<PathBuf>> {
    stops[..at].iter().rev().cloned().map(Some).chain([None]).chain(stops[at..].iter().rev().cloned().map(Some)).collect()
}

#[test]
fn a_folder_that_the_window_holds_two_ways_is_one_stop_of_the_ring_beside_another_folder_in_either_direction_from_off_and_from_every_way_it_is_written() {
    // The first of the ways that a folder is written in the window's list is the one that stays, wherever it stands in the list. A Unix tells the ways apart: each is a folder of its own.
    let orders: [([&str; 4], [&str; 2]); 3] = [
        ([LISTED, SHELL, LONG, ARCHIVE], [LISTED, ARCHIVE]),
        ([SHELL, ARCHIVE, LISTED, LONG], [SHELL, ARCHIVE]),
        ([ARCHIVE, LONG, SHELL, LISTED], [ARCHIVE, LONG]),
    ];
    for (folders, once) in orders {
        let stops: Vec<PathBuf> = if cfg!(windows) { once.iter().copied().map(path).collect() } else { folders.iter().copied().map(path).collect() };
        let scope = window_of(&folders);
        let offered = Offered::of(&Facets::default(), Some(&scope));
        assert_eq!(offered.projects, stops, "{folders:?}: nothing was looked for, so the window's list is offered, each folder once");
        // What the look found is offered the same way: a look that filed a folder under two of its ways would not make two stops of it.
        let said = Facets { projects: folders.iter().copied().map(|folder| (path(folder), 1)).collect(), agents: Vec::new() };
        assert_eq!(Offered::of(&said, Some(&scope)).projects, stops, "{folders:?}: what the look found");
        let (forward, back) = round_of(&stops);
        assert_eq!(pressed(&offered, true, stops.len() + 1), forward, "{folders:?} forward from off: each stop once, and then off");
        assert_eq!(pressed(&offered, false, stops.len() + 1), back, "{folders:?} back from off: each stop once, and then off");
        for kept in folders {
            let place = stops.iter().position(|stop| crate::os_fs::same_place(stop, Path::new(kept))).expect("a folder that the window holds is a stop, or the same place as one");
            assert_eq!(walked(kept, &offered, true, stops.len() + 1), ahead_of(&stops, place), "{kept} forward: the stops after its place, off, and then its place");
            assert_eq!(walked(kept, &offered, false, stops.len() + 1), behind_of(&stops, place), "{kept} back: the stops before its place, off, and then its place");
            for forward in [true, false] {
                let after = turned(Some(kept), &offered, forward);
                assert!(!one_place(Path::new(kept), &after), "{kept}: a press must not end on the folder it began on ({after:?})");
            }
        }
    }
}

#[test]
fn folders_that_are_other_places_stay_stops_of_their_own_beside_a_folder_that_is_held_twice() {
    for &(one, other, windows_says) in PAIRS {
        for (first, second) in [(one, other), (other, one)] {
            let folders = [ELSEWHERE_A, first, second, ELSEWHERE_B];
            let named: Vec<&str> = if held(first, second, windows_says) { vec![ELSEWHERE_A, first, ELSEWHERE_B] } else { folders.to_vec() };
            let stops: Vec<PathBuf> = named.into_iter().map(path).collect();
            let offered = Offered::of(&Facets::default(), Some(&window_of(&folders)));
            assert_eq!(offered.projects, stops, "{first} and {second}: one stop where they are one place, and two where they are not");
            let (forward, back) = round_of(&stops);
            assert_eq!((pressed(&offered, true, stops.len() + 1), pressed(&offered, false, stops.len() + 1)), (forward, back), "{first} and {second}: a round of presses");
        }
    }
}

#[test]
fn the_project_that_was_turned_to_stays_as_it_was_written_through_back_and_a_look_that_comes_late_while_the_window_holds_its_folder_two_ways() {
    let others = Narrowing { agent: Some(Product::Claude), author: Some(Who::You), period: Period::Week, archive: Archive::Hidden, ..Narrowing::default() };
    // The window lists two projects, and the chip is turned to the first of them.
    let before = Offered::of(&Facets::default(), Some(&window_of(&[LISTED, ARCHIVE])));
    let mut narrowing = others.clone();
    filters::turn(&mut narrowing, Chip::Project, true, &before);
    assert_eq!(narrowing.project, at(LISTED));
    // A message of that folder is gone to, and two panes work in it, their folders written two other ways (small letters, the long form of a canonical path). Back brings the search in front as it was left, and what it
    // looks through is made again.
    let left = narrowing.clone();
    let again = window_of(&[LISTED, ARCHIVE, SHELL, LONG]);
    let listed = Offered::of(&Facets::default(), Some(&again));
    let stops: Vec<PathBuf> = if cfg!(windows) { [LISTED, ARCHIVE].into_iter().map(path).collect() } else { [LISTED, ARCHIVE, SHELL, LONG].into_iter().map(path).collect() };
    assert_eq!(listed.projects, stops, "the folder is one stop, as the window lists it");
    for (forward, expected) in [(true, ahead_of(&stops, 0)), (false, behind_of(&stops, 0))] {
        let mut narrowing = left.clone();
        for (press, stop) in expected.iter().enumerate() {
            filters::turn(&mut narrowing, Chip::Project, forward, &listed);
            assert_eq!(&narrowing.project, stop, "press {press}, forward {forward}: the next place, and never the folder again");
            assert_eq!((narrowing.agent, narrowing.author, narrowing.period, narrowing.archive), (others.agent, others.author, others.period, others.archive), "the other chips stay as they were");
        }
    }
    // The look comes late: it found the Threads of the folder as the one that was gone to wrote it, and those of the other folder, and the chip is offered what it found.
    let late = Facets { projects: vec![(path(LONG), 2), (path(ARCHIVE), 1)], agents: Vec::new() };
    let found = Offered::of(&late, Some(&again));
    assert_eq!(found.projects, [path(LONG), path(ARCHIVE)]);
    if cfg!(windows) {
        assert_eq!((turned(Some(LISTED), &found, true), turned(Some(LISTED), &found, false)), (at(ARCHIVE), None), "`\\\\?\\C:\\Work\\Api` is the folder `C:\\Work\\Api` is: the chip goes on from where that one stands");
    } else {
        assert_eq!((turned(Some(LISTED), &found, true), turned(Some(LISTED), &found, false)), (at(LONG), None), "three folders to a Unix: the one that was turned to stands first after off");
    }
    assert_eq!(left.project, at(LISTED), "the folder that was turned to is still written as it was turned to");
}

//! The views that a person keeps for the Board (`view_sets`): saved, saved again, renamed, deleted and recalled; what a recall does with a project that was closed or an agent that is gone; and the
//! file that keeps them, which is read hard and written whole. Nothing here is a window; the files are the test's own, in a folder that is gone when the test ends.

use super::*;
use crate::workspace::overview::view_filter::{Facet, Value};

/// The file of a test: in a folder of its own, not made yet.
fn file(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("board-views-{name}")).join("board_views.json")
}

fn projects(list: &[&str]) -> View {
    View { projects: list.iter().map(|value| value.to_string()).collect(), ..View::default() }
}

fn known_projects(list: &[&str]) -> Known {
    let value = |key: &&str| Value { key: key.to_string(), name: key.to_string(), cards: 1 };
    Known { projects: list.iter().map(value).collect(), ..Known::default() }
}

#[test]
fn a_view_is_kept_under_its_cleaned_name_and_a_name_that_is_taken_keeps_the_new_choices_in_its_place() {
    let mut views = Views::default();
    assert_eq!(views.save("  Morning \n", &projects(&["/w/app"])), Some(0));
    assert_eq!(views.sets[0].name, "Morning", "blanks at the ends and a line break are not part of a name");
    assert_eq!(views.save("Evening", &projects(&["/w/docs"])), Some(1));
    assert_eq!(views.save("morning", &projects(&["/w/app", "/w/docs"])), Some(0), "the list does not tell Morning from morning: the view is the same one");
    assert_eq!(views.sets.len(), 2);
    assert_eq!(views.sets[0].name, "Morning", "it keeps the name it was given");
    assert_eq!(views.sets[0].projects, ["/w/app", "/w/docs"], "and has the choices that were saved last");
}

#[test]
fn nothing_is_kept_for_a_name_with_nothing_in_it_a_view_that_chooses_nothing_or_a_list_that_is_full() {
    let mut views = Views::default();
    assert_eq!(views.save("   ", &projects(&["/w/app"])), None);
    assert_eq!(views.save("Empty", &View::default()), None, "a view that chooses nothing is the Board as it is");
    for n in 0..MOST {
        assert!(views.save(&format!("View {n}"), &projects(&["/w/app"])).is_some());
    }
    assert_eq!(views.save("One too many", &projects(&["/w/app"])), None, "a new name past the most is not kept");
    assert_eq!(views.save("view 3", &projects(&["/w/docs"])), Some(3), "a name that is kept already is still changed");
    assert_eq!(views.sets.len(), MOST);
}

#[test]
fn a_view_is_renamed_to_a_name_no_other_view_has_and_taken_away_by_its_place() {
    let mut views = Views::default();
    views.save("One", &projects(&["/w/a"]));
    views.save("Two", &projects(&["/w/b"]));
    assert_eq!(views.rename(1, "One"), None, "another view has it");
    assert_eq!(views.rename(1, " Second "), Some("Second".to_string()));
    assert_eq!(views.rename(0, "ONE"), Some("ONE".to_string()), "a view may change only the case of its own letters");
    assert_eq!(views.rename(5, "Nowhere"), None);
    assert_eq!(views.rename(0, "  "), None);
    assert_eq!(views.sets[1].projects, ["/w/b"], "a rename keeps the choices");
    assert_eq!(views.delete(0).map(|set| set.name), Some("ONE".to_string()));
    assert_eq!(views.delete(3), None);
    assert_eq!(views.find("second"), Some(0), "the view that stood after it is at its place now");
}

#[test]
fn a_new_view_is_called_by_the_first_name_that_no_view_has() {
    let mut views = Views::default();
    assert_eq!(views.fresh_name("View"), "View");
    views.save("View", &projects(&["/w/a"]));
    views.save("view 2", &projects(&["/w/a"]));
    assert_eq!(views.fresh_name("View"), "View 3");
}

#[test]
fn a_recall_brings_back_what_the_board_has_and_says_what_it_has_not() {
    let set = Saved {
        name: "Review".into(),
        projects: vec!["/w/app".into(), "/w/closed".into()],
        computers: vec!["laptop".into()],
        agents: vec!["Codex".into(), "Gone".into()],
        lanes: vec!["needs".into(), "no such lane".into()],
    };
    let known = Known {
        agents: vec![Value { key: "Codex".into(), name: "Codex".into(), cards: 2 }],
        ..known_projects(&["/w/app", "/w/docs"])
    };
    let back = recall(&set, &known);
    assert_eq!(back.view.projects, ["/w/app"]);
    assert_eq!(back.view.agents, ["Codex"]);
    assert!(back.view.computers.is_empty(), "a Computer that this Board has no card of is let go of");
    assert_eq!(back.view.lanes, [Lane::Needs], "and so is a lane that this version does not know");
    assert_eq!(back.gone, ["closed", "laptop", "Gone"], "a project is said by its folder's name");
}

#[test]
fn a_recall_of_a_view_whose_values_are_all_gone_shows_every_card_and_says_why() {
    let set = Saved::of("Old", &projects(&["/w/closed"]));
    let back = recall(&set, &known_projects(&["/w/app", "/w/docs"]));
    assert!(back.view.is_empty(), "the Board is not emptied by a project that is not there");
    assert_eq!(back.gone, ["closed"]);
}

#[test]
fn the_views_are_written_whole_and_read_again_as_they_were() {
    let path = file("round");
    let mut views = Views::default();
    views.save("Review", &View { lanes: vec![Lane::Needs, Lane::Done], ..projects(&["/w/app"]) });
    views.save("Day", &View { agents: vec!["Codex".into()], ..View::default() });
    assert!(views.save_to(&path), "the file is written, with the folder made");
    assert_eq!(Views::load(&path), views);
    assert_eq!(views.sets[0].view().describe(), "project=/w/app lane=needs lane=done");
}

#[test]
fn a_file_that_is_not_there_is_no_views_and_one_that_cannot_be_read_is_kept_beside_and_is_no_views() {
    assert_eq!(Views::load(&file("none")), Views::default());
    let path = file("garbled");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, b"{\"sets\": [ {\"name\": ").unwrap();
    assert_eq!(Views::load(&path), Views::default());
    assert!(path.with_extension("json.bad").exists(), "what was there is kept beside, before a save takes its place");
}

#[test]
fn a_file_that_a_hand_made_is_believed_only_as_far_as_it_makes_sense() {
    let path = file("hand");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let json = serde_json::json!({
        "sets": [
            { "name": "  Good  ", "projects": ["/w/a", "/w/a", " "], "lanes": ["needs"], "from_a_later_version": 7 },
            { "name": "good", "projects": ["/w/other"] },
            { "name": "\n\t", "projects": ["/w/blank"] },
            { "name": "Next" },
        ]
    });
    std::fs::write(&path, serde_json::to_vec(&json).unwrap()).unwrap();
    let views = Views::load(&path);
    let names: Vec<&str> = views.sets.iter().map(|set| set.name.as_str()).collect();
    assert_eq!(names, ["Good", "Next"], "a name is cleaned, one that has nothing in it or is taken is dropped, and the first of two of one name stays");
    assert_eq!(views.sets[0].projects, ["/w/a"], "a value is kept once and a blank one is not kept");
    assert_eq!(views.sets[0].view().lanes, [Lane::Needs]);
}

#[test]
fn a_file_with_more_views_than_are_kept_is_cut_and_one_that_is_huge_is_not_read() {
    let path = file("many");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let sets: Vec<serde_json::Value> = (0..MOST + 5).map(|n| serde_json::json!({ "name": format!("View {n}"), "projects": ["/w/a"] })).collect();
    std::fs::write(&path, serde_json::to_vec(&serde_json::json!({ "sets": sets })).unwrap()).unwrap();
    assert_eq!(Views::load(&path).sets.len(), MOST);
    let huge = file("huge");
    std::fs::create_dir_all(huge.parent().unwrap()).unwrap();
    let big = serde_json::json!({ "sets": [{ "name": "Big", "projects": vec!["/w/a"; 40_000] }] });
    std::fs::write(&huge, serde_json::to_vec(&big).unwrap()).unwrap();
    assert_eq!(Views::load(&huge), Views::default(), "a file past the room that views need is not read");
}

#[test]
fn a_view_of_a_facet_is_chosen_by_the_name_it_was_kept_with() {
    let kept = Saved::of("Mixed", &View::default().toggled(Facet::Agent, "Codex").toggled(Facet::Lane, "working"));
    assert_eq!(kept.count(), 2);
    assert!(kept.view().has(Facet::Agent, "Codex") && kept.view().has(Facet::Lane, "working"));
}

#[test]
fn a_folder_that_is_gone_is_not_brought_back_as_another_folder_of_the_same_name_and_is_not_told_as_it() {
    // `/w/app` was renamed; the Board has `/old/app`, which ends the same, and `/w/docs`.
    let set = Saved::of("App", &projects(&["/w/app"]));
    let back = recall(&set, &known_projects(&["/old/app", "/w/docs"]));
    assert!(back.view.is_empty(), "a folder of the same name somewhere else is another project: the view does not fall back to it");
    assert_eq!(back.gone, ["w/app"], "the folder that is gone is told by two parts of its path, as two projects end the same, so it is not told as the `app` that the Board has");
    // Where no project of the Board ends the same, the last part is enough.
    let back = recall(&set, &known_projects(&["/old/site", "/w/docs"]));
    assert_eq!(back.gone, ["app"]);
}

#[test]
fn two_folders_that_are_gone_and_end_the_same_are_told_apart() {
    let set = Saved::of("Both", &projects(&["/w/a/app", "/w/b/app", "/w/docs"]));
    let back = recall(&set, &known_projects(&["/w/docs"]));
    assert_eq!(back.view.projects, ["/w/docs"]);
    assert_eq!(back.gone, ["a/app", "b/app"]);
}

#[test]
fn keeping_a_view_again_that_came_back_without_a_folder_changes_that_view_only() {
    let mut views = Views::default();
    views.save("Mixed", &View { agents: vec!["Codex".into()], lanes: vec![Lane::Working], ..projects(&["/w/docs", "/w/app"]) });
    views.save("Site", &projects(&["/w/site", "/w/closed"]));
    let before = views.clone();
    let known = Known { agents: vec![Value { key: "Codex".into(), name: "Codex".into(), cards: 1 }], ..known_projects(&["/w/app", "/w/site"]) };
    let back = recall(&views.sets[0], &known);
    assert_eq!(back.gone, ["docs"]);
    assert_eq!(views, before, "a recall changes nothing that is kept");
    // What stands is kept under the same name: the choices that were left, and not the folder that is gone.
    assert_eq!(views.save("mixed", &back.view), Some(0));
    assert_eq!(views.sets.len(), 2);
    assert_eq!(views.sets[0].projects, ["/w/app"]);
    assert_eq!((views.sets[0].agents.clone(), views.sets[0].lanes.clone()), (vec!["Codex".to_string()], vec!["working".to_string()]));
    assert_eq!(views.sets[1], before.sets[1], "the other view is as it was, with the folder of its own that is gone");
}

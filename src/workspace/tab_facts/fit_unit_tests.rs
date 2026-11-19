//! The facts under the name of a row of the tab's card give way as the third rule of a block says (design62_blocks_cards_look, his A949e): the path from its left, the model kept, and no fact
//! cut in the middle. Pure: the room here is a count of letters, where the card's own is the width of the text as the window draws it (`fit_tests`).

use super::fit::{Place, fit};
use crate::agent_row;

fn place(folder: Option<&str>, how: Option<&str>) -> Place {
    Place { folder: folder.map(str::to_string), branch: None, how: how.map(str::to_string) }
}

/// A room of `letters` letters, each as wide as another.
fn room(letters: usize) -> impl Fn(&str) -> bool {
    move |text| text.chars().count() <= letters
}

const MODEL: &str = "GLM-5.3-Flash Unconstrained";

#[test]
fn the_path_gives_way_from_its_left_then_the_level_then_the_path_and_the_model_stays_whole_to_the_last() {
    // His picture of the card (`a949_03`): `~/Documents/Qoder · GLM-5.3-Flash Unconso… · …`, cut in the middle of the model, which is the fact that was wanted.
    let whole = place(Some("~/Documents/Qoder"), Some(&format!("{MODEL} \u{b7} medium")));
    let said = |letters: usize| fit(whole.clone(), room(letters)).joined();
    assert_eq!(said(56), "~/Documents/Qoder \u{b7} GLM-5.3-Flash Unconstrained \u{b7} medium", "what fits is not touched");
    assert_eq!(said(50), "\u{2026}/Qoder \u{b7} GLM-5.3-Flash Unconstrained \u{b7} medium", "the path gives way first, from its left");
    assert_eq!(said(40), "\u{2026}/Qoder \u{b7} GLM-5.3-Flash Unconstrained", "then the level of the model");
    assert_eq!(said(30), MODEL, "then the path");
    assert_eq!(said(20), MODEL, "a model that is longer than the room is left whole to the box: it is the last thing there is to cut");
}

#[test]
fn a_folder_with_nothing_else_gives_way_by_its_letters_from_the_left_and_is_gone_before_it_is_a_stub() {
    let folder = place(Some("~/work/a-very-long-project-folder"), None);
    let said = |letters: usize| fit(folder.clone(), room(letters)).joined();
    assert_eq!(said(33), "~/work/a-very-long-project-folder");
    assert_eq!(said(28), "\u{2026}/a-very-long-project-folder", "the first components go whole");
    assert_eq!(said(24), "\u{2026}ery-long-project-folder", "then the letters of the last one, from its left");
    assert_eq!(said(7), "\u{2026}folder", "down to a few letters");
    assert_eq!(said(6), "", "a room that holds less than a path of a few letters has no path, and not a stub of one");
}

/// A folder of Windows that is not under the home folder is told with `\` and a drive, and gives way by its components as one with `/` does. A Unix reads a `\` as a letter of a
/// name, so the same words are one component there.
#[test]
#[cfg(windows)]
fn a_folder_of_a_drive_gives_way_by_its_components_as_one_with_slashes_does() {
    let folder = place(Some(r"D:\work\a-very-long-project-folder"), None);
    let said = |letters: usize| fit(folder.clone(), room(letters)).joined();
    assert_eq!(said(34), r"D:\work\a-very-long-project-folder");
    assert_eq!(said(28), "\u{2026}/a-very-long-project-folder", "the drive and the first folder go whole");
    assert_eq!(said(24), "\u{2026}ery-long-project-folder", "then the letters of the last one, from its left");
    let share = place(Some(r"\\host\share\a-very-long-project-folder"), None);
    assert_eq!(fit(share, room(28)).joined(), "\u{2026}/a-very-long-project-folder", "a share goes the same way");
}

#[test]
fn a_path_is_cut_by_whole_clusters_and_never_through_a_family_of_emoji() {
    let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
    let folder = place(Some(&format!("~/dev/{family}team-notes")), None);
    let said = |letters: usize| fit(folder.clone(), room(letters)).joined();
    assert_eq!(said(19), format!("\u{2026}/{family}team-notes"), "the family fits whole where its place is kept");
    let cut = said(12);
    assert_eq!(cut, "\u{2026}team-notes", "a cut that would tear the family leaves it out whole");
    assert!(!cut.contains('\u{200d}'), "no joiner is left hanging: {cut:?}");
}

#[test]
fn what_stands_in_the_room_is_joined_as_the_row_joins_it() {
    let row = agent_row::Row {
        folder: Some(" ~/p ".into()),
        branch: Some("main".into()),
        how: Some("Sonnet 5.5 \u{b7} high".into()),
        ..agent_row::Row::default()
    };
    let place = Place { folder: row.folder.clone(), branch: row.branch.clone(), how: row.how.clone() };
    assert_eq!(agent_row::lines(&row, 264.0).place, Some(place.joined()), "the measure is of the very line the row draws");
}

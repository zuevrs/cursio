//! What the Command line row says of the first run (`build115_new_tab_starts_calm`, t6): that Cursio linked the command by itself when it first ran, with
//! Remove beside it; that a person who removed it is not given one again by Cursio, and says so; and that a copy that is not in Applications says in one
//! line why it is left alone, with the line to link it by hand where a link would last. The words are data (`row_view`), so no window is needed; the
//! made-up Mac keeps its mark in memory, which the last test shows.

use super::*;
use std::path::PathBuf;

fn home() -> PathBuf {
    PathBuf::from("/Users/me")
}

fn linked() -> State {
    State::Linked { at: PathBuf::from("/Users/me/.local/bin/cursio") }
}

fn first(marker: Marker) -> Facts {
    Facts { first: Some(marker), ..Facts::default() }
}

#[test]
fn a_link_that_cursio_made_at_its_first_run_says_so_and_offers_remove() {
    let said = row_view(Some(&linked()), None, &home(), &first(Marker::Linked));
    assert_eq!(said.detail, "Cursio linked it when it first ran: ~/.local/bin/cursio goes to this app");
    assert_eq!(said.presses, vec![Press::Remove]);
    assert_eq!(said.describe, "linked at the first run, ~/.local/bin/cursio");
    assert!(!said.wrong);
}

#[test]
fn a_link_that_the_person_made_or_that_was_there_says_what_it_always_said() {
    for facts in [Facts::default(), first(Marker::Asked), first(Marker::Left), first(Marker::Removed)] {
        let said = row_view(Some(&linked()), None, &home(), &facts);
        assert_eq!(said.detail, "On your PATH: ~/.local/bin/cursio goes to this app", "{facts:?}");
        assert_eq!(said.describe, "linked, ~/.local/bin/cursio");
    }
}

#[test]
fn a_person_who_removed_the_link_is_told_that_cursio_does_not_put_it_back_by_itself_and_can_press_install() {
    let missing = State::Missing { place: Some(PathBuf::from("/Users/me/.local/bin")) };
    let said = row_view(Some(&missing), None, &home(), &first(Marker::Removed));
    assert_eq!(said.detail, "Lets any terminal run cursio: a link in ~/.local/bin. You removed it, so Cursio does not put it back by itself");
    assert_eq!(said.presses, vec![Press::Install], "the person can still ask for it");
    assert_eq!(said.describe, "missing, place ~/.local/bin, removed by you");
    // Every other mark leaves the row as it was.
    for facts in [Facts::default(), first(Marker::Linked), first(Marker::Asked), first(Marker::Left)] {
        let said = row_view(Some(&missing), None, &home(), &facts);
        assert_eq!(said.detail, "Lets any terminal run cursio: a link in ~/.local/bin", "{facts:?}");
    }
}

#[test]
fn a_copy_in_a_folder_of_downloads_says_why_in_one_line_and_gives_the_line_to_run() {
    let command = "ln -sf '/Users/me/Downloads/Cursio.app/Contents/MacOS/cursio' '/Users/me/.local/bin/cursio'".to_string();
    let facts = Facts { outside: Some((Outside::Elsewhere, Some(command.clone()))), ..Facts::default() };
    let said = row_view(Some(&State::NotInApplications), None, &home(), &facts);
    assert!(said.detail.starts_with("This copy is not in Applications, so Cursio left the command alone: a link to it would break when it moves."), "{}", said.detail);
    assert!(said.detail.ends_with(&format!("To link it yourself, run: {command}")), "{}", said.detail);
    assert_eq!(said.presses, vec![Press::Copy], "the line can be copied");
    assert_eq!(said.describe, "not in applications, in another folder");
    assert!(!said.detail.contains('\n'), "one line");
}

#[test]
fn a_copy_on_a_disk_image_or_run_from_a_moved_place_is_told_to_go_to_applications_and_is_given_no_line() {
    for (kind, describe) in [(Outside::Image, "on a disk image"), (Outside::Moved, "moved by macOS")] {
        let facts = Facts { outside: Some((kind, None)), ..Facts::default() };
        let said = row_view(Some(&State::NotInApplications), None, &home(), &facts);
        assert!(said.detail.contains("move it to Applications") || said.detail.contains("drag it to Applications"), "{}", said.detail);
        assert!(!said.detail.contains("ln -s") && said.presses.is_empty(), "a link that would not last is not offered: {said:?}");
        assert_eq!(said.describe, format!("not in applications, {describe}"));
    }
    // Where the copy's place is not known, the row says what it always said.
    let said = row_view(Some(&State::NotInApplications), None, &home(), &Facts::default());
    assert_eq!(said.detail, "Available when Cursio is in Applications");
}

#[test]
fn a_press_of_remove_on_the_made_up_mac_is_kept_in_memory_and_install_makes_the_link_the_persons_own() {
    // The Mac is a made-up one, as in every test: the mark is kept in the page, never in the data folder of the machine that runs the test.
    let mut line = CommandLine::default();
    line.world = Some(World::made_up(Made::Linked));
    line.made = Some(Made::Linked);
    line.standing = line.world.as_ref().map(World::state);
    assert_eq!(line.view().presses, vec![Press::Remove]);
    let on_disk = first_run::read(&crate::config::data_dir());
    line.keep(Marker::Removed);
    assert_eq!(line.facts.first, Some(Marker::Removed));
    assert_eq!(first_run::read(&crate::config::data_dir()), on_disk, "the data folder of this machine was not written");
    line.keep(Marker::Asked);
    assert_eq!(line.facts.first, Some(Marker::Asked));
    // And the page learns where a copy outside Applications stands from the Mac it asked.
    line.world = Some(World::made_up(Made::Outside));
    line.made = Some(Made::Outside);
    line.learn();
    assert_eq!(line.facts.outside.as_ref().map(|(kind, _)| *kind), Some(Outside::Elsewhere));
}

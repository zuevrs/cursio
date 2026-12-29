//! What an Undo that was cut off with its process leaves in the person's own folder (`clear_pieces_of_crashes`): the piece beside a file that `put` had made and not yet moved into its place. The
//! next `put` into that folder, in another process, takes away the pieces of processes that are gone, and only those.

use super::*;
use crate::testkit::scratch::Scratch;

/// The number of a process that has ended: nothing carries it now.
fn gone_process() -> u32 {
    let mut child = Command::new("true").spawn().expect("a program that ends at once");
    let number = child.id();
    child.wait().expect("it ends");
    number
}

#[test]
fn a_piece_that_a_cut_off_undo_left_is_taken_away_by_the_next_put_into_its_folder() {
    let place = Scratch::new("crash-pieces");
    let top = place.create().to_path_buf();
    std::fs::create_dir(top.join("sub")).unwrap();
    std::fs::write(top.join("sub/a.txt"), "changed by the turn").unwrap();
    // The piece of an Undo that was killed between the making of it and the move into place.
    let gone = top.join("sub").join(format!("{UNDO_PIECE}{}-41", gone_process()));
    std::fs::write(&gone, "the half of a file").unwrap();
    // What a process that still runs is putting back now, and what is this process's own, stay.
    let mut other = Command::new("sleep").arg("30").spawn().expect("a program that runs for a while");
    let running = top.join("sub").join(format!("{UNDO_PIECE}{}-7", other.id()));
    std::fs::write(&running, "a second window is at it").unwrap();
    let own = top.join("sub").join(format!("{UNDO_PIECE}{}-900000", std::process::id()));
    std::fs::write(&own, "this process").unwrap();
    // Files of the person's whose names only begin the same way are theirs.
    let theirs: Vec<PathBuf> = [format!("{UNDO_PIECE}notes"), format!("{UNDO_PIECE}12-x"), format!("{UNDO_PIECE}-5"), format!("{UNDO_PIECE}")]
        .iter()
        .map(|name| top.join("sub").join(name))
        .collect();
    for file in &theirs {
        std::fs::write(file, "mine").unwrap();
    }

    put(&top, Path::new("sub/a.txt"), 0o100644, b"back as it was").unwrap();

    let kept = [running.exists(), own.exists(), theirs.iter().all(|file| file.exists())];
    let _ = other.kill();
    let _ = other.wait();
    assert!(!gone.exists(), "the piece of a process that is gone is taken away");
    assert_eq!(kept, [true, true, true], "a piece of a process that runs, this process's own and the person's files are left");
    assert_eq!(std::fs::read_to_string(top.join("sub/a.txt")).unwrap(), "back as it was");
}

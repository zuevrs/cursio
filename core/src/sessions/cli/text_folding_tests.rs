//! The table that `cursio sessions` prints: the folder of a session is in a column of cells, counted as a terminal gives them (a han takes two, a
//! mark that goes on its letter none), and not in `char`s. A folder named in Russian is one cell for each letter.
use super::*;
use crate::testkit::text_folding_pairs::{self as pairs, COLUMN_NAMES};
use std::time::SystemTime;

fn past(id: usize, folder: &str) -> Past {
    Past {
        product: crate::sessions::Product::Claude,
        id: format!("id-{id}"),
        title: "@ asked".into(),
        cwd: PathBuf::from(format!("/work/{folder}")),
        at: SystemTime::UNIX_EPOCH,
        file: None,
        archived: false,
        named: false,
    }
}

#[test]
fn the_table_of_sessions_has_the_title_at_one_cell_in_every_row_whatever_room_a_folder_takes() {
    let found: Vec<Past> = COLUMN_NAMES.iter().enumerate().map(|(n, folder)| past(n, folder)).collect();
    let text = table(&found);
    let at: Vec<usize> = text.lines().map(|line| pairs::cell_of(line, "@")).collect();
    assert!(at.windows(2).all(|two| two[0] == two[1]), "the title starts at one cell in every row: {at:?}\n{text}");
}

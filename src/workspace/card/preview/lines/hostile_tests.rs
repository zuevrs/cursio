//! A file that is opened in the preview is whatever is in the project: any script, tabs, control characters, line ends of both kinds.
//! The colours that come out go to a drawing call that refuses a range that is not on the edges of letters.

use super::*;
use crate::testkit::hostile;

/// The 34 languages that are told apart, by the words that a fence names them with.
fn languages() -> Vec<Lang> {
    let all: Vec<_> = [
        "rust", "js", "ts", "json", "toml", "yaml", "python", "sh", "console", "go", "c", "cpp", "java", "kotlin", "swift", "html", "css", "sql", "diff",
        "dockerfile", "ruby", "lua", "md", "powershell", "protobuf", "scala", "groovy", "gradle", "cmake", "ini", "properties", "r", "perl", "latex",
    ]
    .into_iter()
    .filter_map(Lang::from_fence)
    .collect();
    assert_eq!(all.len(), 34, "a language was left out");
    all
}

#[test]
fn the_parts_of_every_row_are_whole_letters_in_order_whatever_the_file_says() {
    for lang in languages() {
        for (name, text) in hostile::texts() {
            let crlf = text.replace('\n', "\r\n");
            let tabbed = text.lines().map(|line| format!("\t{line}\t")).collect::<Vec<_>>().join("\n");
            for file in [&text, &crlf, &tabbed] {
                let rows = rows_of(file, Some(lang));
                assert_eq!(rows.len(), file.lines().count(), "{lang:?} `{name}`: a row for each line");
                for (row, line) in rows.iter().zip(file.lines()) {
                    assert_eq!(&*row.text, line.replace('\t', "    "), "{lang:?} `{name}`: the row is the line with its tabs spread");
                    let mut at = 0;
                    for (range, _) in &row.parts {
                        assert!(
                            range.start >= at && range.start <= range.end && range.end <= row.text.len(),
                            "{lang:?} `{name}`: {range:?} of {} bytes, after {at}",
                            row.text.len()
                        );
                        assert!(row.text.is_char_boundary(range.start) && row.text.is_char_boundary(range.end), "{lang:?} `{name}`: {range:?} cuts a letter of {:?}", row.text);
                        at = range.end;
                    }
                }
            }
        }
    }
}

#[test]
fn a_file_of_no_language_has_a_row_for_each_line_and_no_part() {
    for (name, text) in hostile::texts() {
        let rows = rows_of(&text, None);
        assert_eq!(rows.len(), text.lines().count(), "`{name}`");
        assert!(rows.iter().all(|row| row.parts.is_empty()), "`{name}`");
    }
}

/// A line of a file that is more than an agent is handed in one paste (`ask::LIMIT`) is cut where a whole cluster ends: a flag, a family of
/// emoji or a letter with its accent at the cut is kept whole or left out.
#[test]
fn one_line_of_a_file_that_is_more_than_the_limit_is_cut_between_whole_clusters() {
    hostile::each_cluster_at_the_cut(ask::LIMIT, "tail", |what, line, kept| {
        let told = snippet(&[line], "");
        assert_eq!(told.lines().nth(1), Some(format!("{kept}\u{2026}").as_str()), "{what} at the cut");
    });
}

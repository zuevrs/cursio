//! The listing lens (`listing_lens`): the text of `ls -l`, `ls -m`, `eza -l --git` and `lsd -l` read as a table of name, size, date and git status, and
//! what a text that is none of those does to the reader: it is no listing, and the window says so and shows nothing.

use super::listing_lens::{self, MOST_BYTES, MOST_NAME, MOST_ROWS, Row, parse};

const LS_BSD: &str = "\
total 24
drwxr-xr-x   5 me  staff   160 Oct 30 12:01 src
-rw-r--r--@  1 me  staff  1234 Oct  3  2025 Cargo.toml
lrwxr-xr-x   1 me  staff    11 Oct 30 12:01 link -> target dir
-rw-r--r--   1 me  staff    12 Oct 30 12:01 my file.txt
";

const LS_GNU: &str = "\
total 8
-rw-r--r-- 1 me me 1234 2025-10-30 12:01 Cargo.toml
drwxr-xr-x 2 me me 4096 2025-10-30 12:01 src
";

const EZA: &str = "\
Permissions Size User Date Modified Git Name
.rw-r--r-- 1.2k me 30 Oct 12:01 -M Cargo.toml
drwxr-xr-x    - me 30 Oct 12:01 -- src
.rw-r--r--  120 me  3 Oct  2025 N- new file.txt
";

const LSD: &str = "\
.rw-r--r-- me staff 1.2 KB Thu Oct 30 12:01:11 2025 Cargo.toml
drwxr-xr-x me staff  160 B Thu Oct 30 12:01:11 2025 src
";

const LS_M: &str = "Cargo.toml, README.md, src, target,\ntests\n";

fn row(name: &str, size: &str, date: &str, git: &str, dir: bool) -> Row {
    Row { name: name.to_string(), size: size.to_string(), date: date.to_string(), git: git.to_string(), dir }
}

fn rows_of(text: &str) -> Vec<Row> {
    parse(text).unwrap_or_else(|| panic!("no listing in {text:?}")).rows
}

#[test]
fn what_ls_l_prints_on_a_mac_is_a_table_with_the_names_whole() {
    assert_eq!(
        rows_of(LS_BSD),
        vec![
            row("src", "160", "Oct 30 12:01", "", true),
            row("Cargo.toml", "1234", "Oct 3 2025", "", false),
            row("link -> target dir", "11", "Oct 30 12:01", "", false),
            row("my file.txt", "12", "Oct 30 12:01", "", false),
        ],
        "the `total` line is no row, the mark of an attribute after the permissions is no part of them, and a name keeps its blanks and its link"
    );
}

#[test]
fn what_ls_l_prints_with_the_iso_dates_and_with_human_sizes_is_read_by_the_same_rule() {
    assert_eq!(rows_of(LS_GNU), vec![row("Cargo.toml", "1234", "2025-10-30 12:01", "", false), row("src", "4096", "2025-10-30 12:01", "", true)]);
    let human = rows_of("-rw-r--r--  1 me  staff   1.2K Oct 30 12:01 Cargo.toml\ndrwxr-xr-x  3 me  staff    96B Oct 30 12:01 src\n");
    assert_eq!(human.iter().map(|row| row.size.as_str()).collect::<Vec<_>>(), ["1.2K", "96B"]);
    // `ls -lo` and `ls -lg` leave out the owner or the group, and the date is found all the same.
    let one_less = rows_of("-rw-r--r--  1 me   1234 Oct 30 12:01 Cargo.toml\n");
    assert_eq!(one_less, vec![row("Cargo.toml", "1234", "Oct 30 12:01", "", false)]);
}

#[test]
fn what_eza_l_git_prints_is_a_table_with_the_status_of_git_in_its_own_column() {
    assert_eq!(
        rows_of(EZA),
        vec![
            row("Cargo.toml", "1.2k", "30 Oct 12:01", "-M", false),
            row("src", "-", "30 Oct 12:01", "--", true),
            row("new file.txt", "120", "3 Oct 2025", "N-", false),
        ],
        "the heading of --header is no row, and the size is the column after the permissions, whose date has the day first"
    );
    // Without --git there is no status, and the name that follows the date is the whole of what follows.
    let plain = rows_of(".rw-r--r-- 1.2k me 30 Oct 12:01 Cargo.toml\n");
    assert_eq!(plain, vec![row("Cargo.toml", "1.2k", "30 Oct 12:01", "", false)]);
}

#[test]
fn what_lsd_l_prints_is_a_table_whose_size_has_its_unit() {
    assert_eq!(
        rows_of(LSD),
        vec![row("Cargo.toml", "1.2 KB", "Thu Oct 30 12:01:11 2025", "", false), row("src", "160 B", "Thu Oct 30 12:01:11 2025", "", true)]
    );
}

#[test]
fn the_picture_that_a_lister_puts_before_a_name_is_not_part_of_it() {
    let with = rows_of(".rw-r--r-- me staff 1.2 KB Thu Oct 30 12:01:11 2025 \u{e5fa} Cargo.toml\ndrwxr-xr-x me staff 160 B Thu Oct 30 12:01:11 2025 \u{f115} src\n");
    assert_eq!(with.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["Cargo.toml", "src"]);
    // A name that begins with a letter and a blank is a name.
    let named = rows_of(".rw-r--r-- me staff 1 B Thu Oct 30 12:01:11 2025 a b\n");
    assert_eq!(named[0].name, "a b");
}

#[test]
fn what_ls_m_prints_is_a_column_of_names() {
    let rows = rows_of(LS_M);
    assert_eq!(rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(), ["Cargo.toml", "README.md", "src", "target", "tests"]);
    assert!(rows.iter().all(|row| row.size.is_empty() && row.date.is_empty() && row.git.is_empty() && !row.dir));
    // A line that is full ends in its comma, and the last line does not: names of one line are read all the same.
    assert_eq!(rows_of("a, b, c\n").len(), 3);
    assert_eq!(rows_of("a, b,\nc, d,\ne\n").len(), 5);
}

#[test]
fn a_text_that_is_none_of_the_shapes_is_no_listing() {
    let broken = LS_BSD.replace("-rw-r--r--   1 me  staff    12 Oct 30 12:01 my file.txt", "something else entirely");
    let cut = "drwxr-xr-x   5 me  staff   160 Oct 30 12:01\n";
    for text in [
        "",
        "\n\n  \n",
        "total 0\n",
        "total 24\n",
        "Cargo.toml  README.md  src  target\n",
        ".:\nCargo.toml\n\n./src:\nmain.rs\n",
        "ls: nope: No such file or directory\n",
        "{\"name\": \"cursio\"}\n",
        "Permissions Size User Date Modified Name\n",
        "-rw-r--r--x  1 me  staff  1234 Oct  3  2025 Cargo.toml\n",
        "-rw-r--r--  1 me  staff  1234 Octember  3  2025 Cargo.toml\n",
        "-rw-r--r--  1 me  staff  1234 Oct 30 25:61 Cargo.toml\n",
        "just one name\n",
        cut,
        &broken,
    ] {
        assert_eq!(parse(text), None, "{text:?}");
    }
}

#[test]
fn one_line_that_is_not_a_row_makes_the_whole_text_no_listing() {
    let with_extra = format!("{LS_BSD}Done.\n");
    assert_eq!(parse(&with_extra), None, "every line is a row, or the text is not what the lens knows");
    let with_heading = format!("src:\n{LS_BSD}");
    assert_eq!(parse(&with_heading), None);
}

#[test]
fn the_table_has_the_name_first_the_size_at_the_right_of_its_column_then_the_date() {
    let table = parse(LS_BSD).expect("a listing");
    let line = |name: &str, size: &str, date: &str| format!("{name:<18}  {size:>4}  {date}");
    let want = [
        line("NAME", "SIZE", "MODIFIED"),
        line("src/", "160", "Oct 30 12:01"),
        line("Cargo.toml", "1234", "Oct 3 2025"),
        line("link -> target dir", "11", "Oct 30 12:01"),
        line("my file.txt", "12", "Oct 30 12:01"),
    ]
    .join("\n");
    assert_eq!(table.text(), want);
}

#[test]
fn the_table_of_a_listing_with_git_says_the_status_in_a_last_column_and_the_other_has_none() {
    let table = parse(EZA).expect("a listing");
    let line = |name: &str, size: &str, date: &str, git: &str| format!("{name:<12}  {size:>4}  {date:<12}  {git}").trim_end().to_string();
    let want = [
        line("NAME", "SIZE", "MODIFIED", "GIT"),
        line("Cargo.toml", "1.2k", "30 Oct 12:01", "-M"),
        line("src/", "-", "30 Oct 12:01", "--"),
        line("new file.txt", "120", "3 Oct 2025", "N-"),
    ]
    .join("\n");
    assert_eq!(table.text(), want);
    let without = parse(LS_BSD).expect("a listing").text();
    assert!(!without.contains("GIT"), "no row says anything of git, so the column is not there: {without}");
    let names = parse(LS_M).expect("a listing").text();
    assert_eq!(names, "NAME\nCargo.toml\nREADME.md\nsrc\ntarget\ntests", "names only: one column");
}

#[test]
fn the_columns_are_counted_in_cells_so_that_a_wide_letter_does_not_push_the_next_one_away() {
    let text = "-rw-r--r--  1 me  staff  10 Oct 30 12:01 日本語.txt\n-rw-r--r--  1 me  staff   2 Oct 30 12:01 a.txt\n";
    let table = parse(text).expect("a listing").text();
    let lines: Vec<&str> = table.lines().collect();
    // The wide name is 10 cells (three wide letters and `.txt`); the other is 5 cells and 5 blanks.
    assert_eq!(lines[1], "日本語.txt    10  Oct 30 12:01");
    assert_eq!(lines[2], "a.txt          2  Oct 30 12:01");
    assert!(lines[0].starts_with("NAME      "), "{}", lines[0]);
}

#[test]
fn a_name_that_is_long_has_its_middle_left_out_and_the_end_of_it_kept() {
    let long = format!("{}.rs", "n".repeat(300));
    let text = format!("-rw-r--r--  1 me  staff  10 Oct 30 12:01 {long}\n-rw-r--r--  1 me  staff   2 Oct 30 12:01 a.txt\n");
    let table = parse(&text).expect("a listing").text();
    let first = table.lines().nth(1).expect("a row");
    let name = first.split("  ").next().expect("a name");
    assert!(name.chars().count() <= MOST_NAME, "{name}");
    assert!(name.contains('\u{2026}') && name.ends_with(".rs"), "{name}");
    assert!(parse(&text).is_some_and(|table| table.rows[0].name == long), "the row keeps the name whole: only the table shortens it");
}

#[test]
fn a_listing_of_more_rows_than_the_lens_reads_is_none_and_one_of_exactly_that_many_is_read() {
    let rows = |count: usize| (0..count).map(|n| format!("-rw-r--r--  1 me  staff  10 Oct 30 12:01 f{n}\n")).collect::<String>();
    assert_eq!(parse(&rows(MOST_ROWS)).map(|table| table.rows.len()), Some(MOST_ROWS));
    assert_eq!(parse(&rows(MOST_ROWS + 1)), None);
}

#[test]
fn a_text_of_more_bytes_than_the_lens_reads_is_none_and_a_line_of_a_megabyte_is_one_line() {
    let mut text = String::from("-rw-r--r--  1 me  staff  10 Oct 30 12:01 a\n");
    text.push_str(&" ".repeat(MOST_BYTES));
    assert_eq!(parse(&text), None);
    let name = "x".repeat(1 << 20);
    let rows = rows_of(&format!("-rw-r--r--  1 me  staff  10 Oct 30 12:01 {name}\n"));
    assert_eq!(rows[0].name.len(), 1 << 20);
    let blanks = " ".repeat(1 << 20);
    assert_eq!(parse(&format!("-rw-r--r--{blanks}1")), None);
    assert_eq!(parse(&"-".repeat(1 << 20)), None);
}

#[test]
fn nothing_in_a_name_changes_the_row_it_is_in() {
    let rows = rows_of(
        "-rw-r--r--  1 me  staff  10 Oct 30 12:01 name\twith\ttabs\n-rw-r--r--  1 me  staff  10 Oct 30 12:01 \u{1f469}\u{200d}\u{1f4bb} work\n-rw-r--r--  1 me  staff  10 Oct 30 12:01 -M x\n",
    );
    assert_eq!(rows[0].name, "name\twith\ttabs");
    assert_eq!(rows[1].name, "\u{1f469}\u{200d}\u{1f4bb} work");
    assert_eq!(rows[2].name, "-M x", "a status is taken only from a row whose date has the day first");
}

#[test]
fn the_words_the_window_says_are_the_ones_pinned() {
    assert_eq!(listing_lens::NOT_A_LISTING, "not a listing I know");
}

#[test]
fn a_table_that_is_a_line_too_long_for_its_block_gives_up_its_heading_and_no_other_is_cut() {
    let table_of = |text: &str| parse(text).expect("a listing").text();
    // `lsd -l` prints a line for each file and none over them: two lines, and the table is a heading and two lines.
    let lsd = table_of(LSD);
    assert_eq!(lsd.lines().count(), 3);
    let fitted = listing_lens::fitted(&lsd, LSD.lines().count());
    assert_eq!(fitted.lines().count(), LSD.lines().count(), "the table ends where the block does");
    assert!(fitted.starts_with("Cargo.toml") && !fitted.contains("NAME"), "{fitted}");
    // `ls -l` has its `total` line and `eza --header` its heading: the block is as long as the table, which is laid whole.
    for (text, name) in [(LS_BSD, "ls -l"), (EZA, "eza --header")] {
        let table = table_of(text);
        assert_eq!(listing_lens::fitted(&table, text.lines().count()), table, "{name}");
        assert!(table.starts_with("NAME"), "{name}");
    }
    // A block that is shorter by more than the heading, or longer than the table, is laid whole too: a lens never cuts a file out of the table.
    let table = table_of(LS_M);
    assert_eq!(table.lines().count(), 6);
    assert_eq!(listing_lens::fitted(&table, LS_M.lines().count()), table, "ls -m: five names in two lines of the block");
    assert_eq!(listing_lens::fitted(&table, 9), table);
    assert_eq!(listing_lens::fitted(&table, 0), table);
    assert_eq!(listing_lens::fitted("NAME", 0), "NAME", "a text of one line has no heading to give up");
    assert_eq!(listing_lens::fitted("", 0), "");
}

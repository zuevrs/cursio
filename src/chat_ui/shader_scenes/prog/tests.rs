//! The table of a scene program: what it reads, in which order a pass finds its textures, and every way a table is refused.

use super::*;

const GOOD: &str = "
# a small scene
fps 60
pixels 1500000
state flock rgba32f fixed 8 3     # one column for each creature
state pond rg16f cells 6
pass fs_flock target flock reads flock
pass fs_pond target pond reads pond flock
pass fs_view target screen reads pond flock
";

#[test]
fn a_table_is_read_with_its_rate_its_textures_and_its_passes_in_the_order_written() {
    let table = Table::parse(GOOD).expect("a good table");
    assert_eq!((table.fps, table.max_pixels), (60.0, 1_500_000));
    assert_eq!(table.kept.iter().map(|kept| kept.name.as_str()).collect::<Vec<_>>(), ["flock", "pond"]);
    assert_eq!((table.kept[0].format, table.kept[0].size), (Format::Rgba32f, Size::Fixed(8, 3)));
    assert_eq!((table.kept[1].format, table.kept[1].size), (Format::Rg16f, Size::Cells(6.0)));
    assert_eq!(table.passes.len(), 3);
    assert_eq!(table.passes[1], Pass { fragment: "fs_pond".to_string(), target: Target::Kept(1), reads: vec![1, 0] }, "a pass finds its textures in the order it names them");
    assert_eq!(table.passes[2].target, Target::Screen);
}

#[test]
fn a_table_that_says_nothing_of_its_rate_or_size_runs_at_thirty_a_second_and_the_usual_most_pixels() {
    let table = Table::parse("pass fs_only target screen").expect("one pass is a table");
    assert_eq!((table.fps, table.max_pixels), (30.0, DEFAULT_PIXELS));
    assert!(table.kept.is_empty() && table.passes[0].reads.is_empty());
}

#[test]
fn texels_follow_the_window_for_cells_and_stay_for_a_fixed_size() {
    assert_eq!(Size::Cells(6.0).texels(1512.0, 945.0), (252, 158), "a partial cell at the edge is a whole texel");
    assert_eq!(Size::Cells(6.0).texels(1.0, 1.0), (1, 1));
    assert_eq!(Size::Fixed(8, 3).texels(1512.0, 945.0), (8, 3));
}

#[test]
fn a_table_is_refused_with_the_line_that_is_wrong() {
    let refused = |text: &str| Table::parse(text).expect_err(text);
    assert!(refused("fps 0\npass a target screen").starts_with("line: 1:"), "a rate under one");
    assert!(refused("fps 61\npass a target screen").starts_with("line: 1:"), "a rate over sixty");
    assert!(refused("fps fast\npass a target screen").starts_with("line: 1:"));
    assert!(refused("pixels 10\npass a target screen").starts_with("line: 1:"));
    assert!(refused("\nstate a rgb8 cells 6\npass a target screen").starts_with("line: 2:"), "a colour format that is not one");
    assert!(refused("state a rgba8 cells 0.5\npass a target screen").starts_with("line: 1:"), "a cell smaller than a point");
    assert!(refused("state a rgba8 fixed 0 3\npass a target screen").starts_with("line: 1:"));
    assert!(refused("state a rgba8 fixed 5000 3\npass a target screen").starts_with("line: 1:"));
    assert!(refused("state a rgba8 wide 3\npass a target screen").starts_with("line: 1:"));
    assert!(refused("state a rgba8 cells 6\nstate a r16f cells 6\npass x target screen").starts_with("line: 2:"), "a name twice");
    assert!(refused("state 9a rgba8 cells 6\npass x target screen").starts_with("line: 1:"));
    assert!(refused("pass a target nowhere").contains("nowhere"), "a target that is kept nowhere");
    assert!(refused("pass a target screen reads nothing").contains("nothing"), "a read of a texture that is not kept");
    assert!(refused("jump 3\npass a target screen").starts_with("line: 1:"));
    assert!(refused("pass a b screen").starts_with("line: 1:"), "the word `target` is missing");
    assert!(refused("pass a target screen reads").starts_with("line: 1:"), "`reads` with no name");
    assert!(refused("pass a target screen extra").starts_with("line: 1:"));
}

#[test]
fn a_pass_reads_at_most_four_textures_and_a_program_keeps_at_most_sixteen() {
    let names: Vec<String> = (0..5).map(|n| format!("s{n}")).collect();
    let mut text: String = names.iter().map(|name| format!("state {name} r16f cells 6\n")).collect();
    text.push_str(&format!("pass a target screen reads {}\n", names.join(" ")));
    assert!(Table::parse(&text).is_err(), "five reads");
    text = text.replace("reads s0 s1 s2 s3 s4", "reads s0 s1 s2 s3");
    assert_eq!(Table::parse(&text).expect("four reads").passes[0].reads, [0, 1, 2, 3]);
    let many: String = (0..=MOST_STATES).map(|n| format!("state s{n} r16f cells 6\n")).collect::<String>() + "pass a target screen\n";
    assert!(Table::parse(&many).unwrap_err().contains("at most"), "seventeen textures");
}

#[test]
fn only_the_last_pass_draws_the_picture_and_a_table_needs_one() {
    assert_eq!(Table::parse("").unwrap_err(), "it has no pass");
    assert!(Table::parse("state a r16f cells 6\npass x target a").unwrap_err().contains("last pass"), "the picture is never drawn");
    assert!(Table::parse("pass x target screen\npass y target screen").unwrap_err().contains("before the last pass"));
    let passes: String = (0..=MOST_PASSES).map(|n| format!("pass p{n} target screen\n")).collect();
    assert!(Table::parse(&passes).unwrap_err().contains("at most"), "more passes than the runner is built for");
}

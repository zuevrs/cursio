/// Where a program is started and its `Child` is thrown away on purpose, and why that is no dead entry. Every other place that starts a program to leave it hands it to `leave_to_itself`.
const THROWN_AWAY_ON_PURPOSE: &[(&str, &str)] = &[
    ("src/mac_install/relaunch.rs", "this program ends at once, and the shell that it started goes on without it, to open the new build"),
    ("src/uninstall/pc.rs", "a PC keeps no dead entry of a program that ended, and what takes Cursio away is started apart as Cursio ends"),
    ("core/src/win_install/beside.rs", "a PC keeps no dead entry of a program that ended, and the small program that is started opens the window and ends"),
    ("core/src/win_install/reopen.rs", "a PC keeps no dead entry of a program that ended, and the helper waits for this program to end"),
];

/// The place where a line that starts a program ends the statement: what is said of the `Child` that it gives back. A start that is the whole of a statement, or is followed only by
/// something that makes nothing of the child (`.map(|_| ())`, `.map(drop)`, `.ok()`, `.is_ok()`, `?;`), throws it away.
fn throws_the_child_away(rest: &str) -> bool {
    let rest = rest.trim();
    matches!(rest, ";" | "?;" | ".ok();" | ".is_ok();") || [".map(|_| ())", ".map(drop)", ".map(std::mem::drop)"].iter().any(|spelling| rest.starts_with(spelling))
}

/// The statement that the line `at` ends or is in: from the line after the last one that ends a statement or opens or closes a block, to `at`.
fn statement_of(lines: &[&str], at: usize) -> String {
    let mut first = at;
    while first > 0 {
        let before = lines[first - 1].trim();
        if before.is_empty() || before.ends_with(';') || before.ends_with('{') || before.ends_with('}') || before.ends_with(',') {
            break;
        }
        first -= 1;
    }
    lines[first..=at].iter().map(|line| line.trim()).collect::<Vec<_>>().join(" ")
}

/// Whether a statement keeps what a start gives back under a name (`let child = ...`, `let mut child = ...`): a name that begins with an underscore is not kept, it is dropped at the end of
/// its block.
fn keeps_the_child(statement: &str) -> bool {
    let Some(after) = statement.trim_start_matches("#[cfg(not(windows))] ").strip_prefix("let ") else { return false };
    let name = after.trim_start().trim_start_matches("mut ").trim_start();
    name.chars().next().is_some_and(|first| first.is_ascii_lowercase()) && name.chars().take_while(|c| c.is_alphanumeric() || *c == '_').count() > 0
}

#[test]
fn no_program_is_started_and_its_child_thrown_away_where_nobody_waits_for_it() {
    let mut found = Vec::new();
    for (file, lines) in crate::inbound_doors_tests::code() {
        let lines = crate::program_table_tests::without_test_items(&lines);
        for (at, line) in lines.iter().enumerate() {
            let Some((_, rest)) = line.split_once(".spawn()") else { continue };
            if !throws_the_child_away(rest) {
                continue;
            }
            let statement = statement_of(&lines, at);
            if keeps_the_child(&statement) || THROWN_AWAY_ON_PURPOSE.iter().any(|(place, _)| *place == file) {
                continue;
            }
            found.push(format!("{file}: {}", crate::graphemes::head(&statement, 140)));
        }
    }
    assert!(
        found.is_empty(),
        "a program is started here and nobody waits for it, so it stays a dead entry in the system's list after it ends (hand the child to `os_process::leave_to_itself`):\n{}",
        found.join("\n")
    );
}

#[test]
fn the_scan_tells_a_child_that_is_kept_from_one_that_is_thrown_away() {
    for (text, thrown) in [
        ("command.spawn().map(|_| ())", true),
        ("let _ = Command::new(\"x\").arg(\"y\").spawn();", true),
        ("command.spawn()?;", true),
        ("command.spawn().map(drop).map_err(|error| error.to_string())", true),
        ("command.spawn().map(std::mem::drop)", true),
        ("command.spawn().map(crate::os_process::leave_to_itself)", false),
        ("let _child = command.spawn()?;", true),
        ("let mut child = command.spawn()?;", false),
        ("let child = Command::new(\"x\").spawn().ok()?;", false),
    ] {
        let at = text.find(".spawn()").expect("a start");
        let rest = &text[at + ".spawn()".len()..];
        let seen = throws_the_child_away(rest) && !keeps_the_child(&statement_of(&[text], 0));
        assert_eq!(seen, thrown, "{text}");
    }
}

//! The scene of a pager in a pane (`release/windows/scenes/16_pager.txt`). A shell that "stays deaf" after `git log` was a pager that was still up: it takes what is typed (a help
//! screen comes of `echo ...`), and `q` gives the prompt back. What is left of it is one thing that the scene shows and that Cursio does not make: an Enter that is already queued
//! when the `less` of Git for Windows leaves is turned into an `m`, which is on the next line, and the line that was typed is not run. These tests read the script, so they run on
//! every system; the scene itself is run on a Windows PC (`release/windows/SCENES.md`).

const SCENE: &str = include_str!("../../release/windows/scenes/16_pager.txt");
const PAGE: &str = include_str!("../../release/windows/SCENES.md");

#[test]
fn the_scene_of_a_pager_makes_a_log_longer_than_a_screen_types_into_the_pager_leaves_it_with_q_and_tries_the_enter_that_comes_with_the_q_and_the_one_that_comes_after() {
    let steps: Vec<&str> = SCENE.lines().filter(|line| !line.starts_with('#') && !line.trim().is_empty()).collect();
    let at = |start: &str| steps.iter().position(|line| line.starts_with(start)).unwrap_or_else(|| panic!("16_pager.txt has no `{start}`"));
    let after = |start: &str, from: usize| from + steps[from..].iter().position(|line| line.starts_with(start)).unwrap_or_else(|| panic!("16_pager.txt has no `{start}` after step {from}"));
    // A log that fits a screen ends the pager by itself (`less` quits when it fits), so the scene makes fifty commits in its own world, and waits for the word that only the end of
    // them says: the line that was typed has the word in it as a sum, which is not the word.
    let made = at("type 1..50 | ForEach-Object { git ");
    assert!(steps[made].contains("-c user.name=S") && steps[made].contains("--allow-empty") && steps[made].contains("echo (\"made\" + 50)"), "{}", steps[made]);
    assert!(made < at("wait_for dump 100000 made50") && at("wait_for dump 100000 made50") < at("type git log --oneline"));
    // The pager is up and takes what is typed after it: the help screen is the proof that the keys went to it, and not to the shell.
    let up = at("dump {{OUT}}\\pager_is_up.txt");
    let typed = after("type echo typed into the pager", up);
    assert!(at("type git log --oneline") < up && up < typed && typed < after("dump {{OUT}}\\pager_takes_the_keys.txt", typed));
    // `q` twice, the first from the help to the pager and the second from the pager to the prompt, and a line typed then is run.
    let first_q = after("type q", typed);
    let second_q = after("type q", first_q + 1);
    assert!(second_q < after("type echo after the pager", second_q) && after("type echo after the pager", second_q) < after("dump {{OUT}}\\shell_hears_after_q.txt", second_q));
    // An Enter 150 ms after the `q` is run as an Enter, and an Enter in the same write as the `q` is the one that comes out as an `m`.
    let late = after("dump {{OUT}}\\enter_150_ms_after_q.txt", second_q);
    let late_q = steps[..late].iter().rposition(|line| *line == "type q").expect("a `q` before the Enter that comes after it");
    assert!(steps[late_q + 1] == "wait 150" && steps[late_q + 2] == "type \\n", "the Enter of the second try comes 150 ms after its `q`");
    let together = after("type q\\n", late);
    assert!(together < after("type echo enter with q", together) && after("type echo enter with q", together) < after("dump {{OUT}}\\enter_with_q.txt", together));
    assert!(SCENE.contains("#@ size 1100 720") && steps.iter().any(|line| line.starts_with("render ")) && steps.iter().any(|line| line.starts_with("dump {{OUT}}\\dump.txt")));
}

#[test]
fn the_page_of_the_scenes_lists_the_scene_of_the_pager_and_says_what_it_shows() {
    assert!(PAGE.contains("`16_pager`"), "the page of the scenes does not list the scene of the pager");
    let line = PAGE.lines().find(|line| line.contains("`16_pager`")).expect("a line of the page");
    assert!(line.contains("pager") && line.contains("`q`") && line.contains("`m`"), "{line}");
    assert!(PAGE.lines().count() <= 40, "the page of the scenes is forty lines at most");
}

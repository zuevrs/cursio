//! The cut of a project's list to the newest `most` rows (`fair_cut`): an agent that is at work all day no longer pushes every old row of a quiet one out.

use super::project_bound_tests::{claude_file, folder, homes_in, omp_file};
use super::*;

#[test]
fn a_busy_agents_new_rows_do_not_push_the_old_rows_of_a_quiet_one_out_of_the_list() {
    let dir = folder("fair-cut");
    let (now, root) = (SystemTime::now(), dir.join("app"));
    let homes = homes_in(&dir);
    // 300 sessions of Claude Code, 100 to 399 seconds old, and three of omp that are five days old: the card reads the newest 200.
    for n in 0..300u64 {
        let id = format!("c{n:03}");
        claude_file(&homes.claude, &root, &id, &format!("asked {id}"), 100 + n, now);
    }
    for (n, id) in ["o1", "o2", "o3"].into_iter().enumerate() {
        omp_file(&homes.omp, &root, id, &format!("asked {id}"), 5 * 86_400 + n as u64, now);
    }
    let found = earlier_listed(&root, &homes, 200, now);
    let ids: Vec<&str> = found.iter().map(|past| past.id.as_str()).collect();
    assert_eq!(found.len(), 200, "the list is as long as it was asked to be");
    assert_eq!(ids[197..], ["o1", "o2", "o3"], "the three of omp are in it, at the end: the order is still by time");
    assert!(ids[..197].iter().enumerate().all(|(n, id)| *id == format!("c{n:03}")), "and the rest are the newest of Claude Code, in order");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A row of `product` that was last written `age` seconds before the moment all the rows here are counted from.
fn row(product: Product, id: &str, age: u64) -> Past {
    let at = UNIX_EPOCH + Duration::from_secs(1_000_000 - age);
    Past { product, id: id.to_string(), title: format!("asked {id}"), cwd: PathBuf::from("/w/app"), at, file: None, archived: false, named: false }
}

/// `count` rows of `product` named `<id>000`, `<id>001` ..., the first `age` seconds old and each next one a second older.
fn rows(product: Product, id: &str, count: u64, age: u64) -> Vec<Past> {
    (0..count).map(|n| row(product, &format!("{id}{n:03}"), age + n)).collect()
}

/// The rows of every agent in one list with the newest first, as `earlier_where` has them when it cuts.
fn by_time(mut rows: Vec<Past>) -> Vec<Past> {
    rows.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| a.id.cmp(&b.id)));
    rows
}

fn ids(rows: &[Past]) -> Vec<&str> {
    rows.iter().map(|past| past.id.as_str()).collect()
}

#[test]
fn a_list_that_fits_in_the_cut_is_left_as_it_is() {
    let list = by_time([rows(Product::Claude, "c", 5, 10), rows(Product::Omp, "o", 3, 1_000)].concat());
    assert_eq!(fair_cut(list.clone(), 8), list, "as many rows as places");
    assert_eq!(fair_cut(list.clone(), 200), list, "and more places than rows");
    assert!(fair_cut(list, 0).is_empty(), "no place is no row");
}

#[test]
fn each_agent_keeps_its_newest_25_and_the_places_that_are_left_go_by_time() {
    // Claude Code was used all day (300 rows, the newest 100 seconds old), Codex two days ago (2 rows), omp last week (40 rows).
    let list = by_time([rows(Product::Claude, "c", 300, 100), rows(Product::Codex, "x", 2, 200_000), rows(Product::Omp, "o", 40, 600_000)].concat());
    let cut = fair_cut(list, 100);
    let of = |product: Product| cut.iter().filter(|past| past.product == product).map(|past| past.id.clone()).collect::<Vec<String>>();
    let named = |letter: &str, count: usize| (0..count).map(|n| format!("{letter}{n:03}")).collect::<Vec<String>>();
    assert_eq!(cut.len(), 100);
    assert_eq!(of(Product::Omp), named("o", 25), "omp keeps its newest 25 though every row of Claude Code is newer");
    assert_eq!(of(Product::Codex), named("x", 2), "Codex has fewer than 25 and keeps what it has");
    assert_eq!(of(Product::Claude), named("c", 73), "and the places that are left, 48, are the newest rows of the rest: all Claude Code's");
    assert!(cut.windows(2).all(|pair| pair[0].at >= pair[1].at), "the list is still the newest first");
}

#[test]
fn a_cut_that_has_not_the_room_for_25_of_each_gives_each_the_room_it_has() {
    let list = by_time([rows(Product::Claude, "c", 10, 10), rows(Product::Omp, "o", 10, 1_000)].concat());
    let cut = fair_cut(list, 4);
    assert_eq!(ids(&cut), ["c000", "c001", "o000", "o001"], "four places and two agents: two rows each");
}

#[test]
fn where_every_agent_is_among_the_newest_the_cut_is_the_cut_by_time() {
    let claude: Vec<Past> = (0..150).map(|n| row(Product::Claude, &format!("c{n:03}"), 100 + 2 * n)).collect();
    let omp: Vec<Past> = (0..150).map(|n| row(Product::Omp, &format!("o{n:03}"), 101 + 2 * n)).collect();
    let list = by_time([claude, omp].concat());
    let by_time_alone = list[..200].to_vec();
    assert_eq!(fair_cut(list, 200), by_time_alone, "nothing is moved in a list where no agent is cut out of it");
}

#[test]
fn one_agent_alone_is_cut_by_time_as_it_was() {
    let list = rows(Product::Claude, "c", 300, 100);
    assert_eq!(fair_cut(list.clone(), 200), list[..200].to_vec());
    assert_eq!(fair_cut(list.clone(), 1), list[..1].to_vec(), "and a list of one row is the newest");
}

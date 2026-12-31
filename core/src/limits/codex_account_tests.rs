//! A reading of Codex is told by Codex's own rollout files, and a rollout says nothing of whose login wrote it: a reading is an account's only by WHERE it was read, the folder of a profile of the store,
//! which is where Codex ran when it was given that folder as its `CODEX_HOME`. So the page of the accounts gives each account the reading of its own folder and nothing of another's, an account that
//! has told none is UNKNOWN (no figure, never a 0%, never the person's own login's or another account's), and a figure that was told and has reset since is unknown as well: a figure of 0 is only
//! for a window that was told at 0 and is still running. Every folder and every rollout here is made up, no Codex was run, and no login was asked.

use super::*;
use crate::accounts;

const NOW: i64 = 1_790_000_000;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("cursio-limits-codex-account-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// The `token_count` line that Codex writes into a rollout, with the 5 hours (`primary`) and the week (`secondary`) as used, both of them resetting `resets_in` seconds from `NOW`.
fn token_count(five: f32, week: f32, resets_in: i64) -> String {
    let at = NOW + resets_in;
    format!(
        r#"{{"timestamp":"2026-09-21T00:00:00Z","type":"event_msg","payload":{{"type":"token_count","info":null,"rate_limits":{{"primary":{{"used_percent":{five},"window_minutes":300,"resets_at":{at}}},"secondary":{{"used_percent":{week},"window_minutes":10080,"resets_at":{at}}}}}}}}}"#
    )
}

/// A rollout in the sessions of the Codex home `home` that tells `lines`.
fn tells(home: &Path, lines: &[String]) {
    let day = home.join("sessions/2026/09/21");
    fs::create_dir_all(&day).unwrap();
    fs::write(day.join("rollout-2026-09-21T00-00-00-fake.jsonl"), lines.join("\n") + "\n").unwrap();
}

/// What the page of the accounts says of each account of `product` in `store`: the 5 hours and the week as whole percents, none where it is unknown.
fn bars(store: &Path, product: Product) -> Vec<(String, Option<u8>, Option<u8>)> {
    accounts::list_in(store, Some(product), NOW).into_iter().map(|info| (info.profile, info.five_hour_pct, info.seven_day_pct)).collect()
}

#[test]
fn each_account_of_codex_has_the_reading_of_its_own_folder_and_one_that_told_none_is_unknown() {
    let store = folder("own-folders");
    let work = accounts::add_in(&store, Product::Codex, "work", NOW).unwrap();
    let team = accounts::add_in(&store, Product::Codex, "team", NOW).unwrap();
    accounts::add_in(&store, Product::Codex, "spare", NOW).unwrap();
    tells(&work.dir, &[token_count(22.0, 8.0, 7200)]);
    tells(&team.dir, &[token_count(55.0, 31.0, 7200)]);
    // The person's own login has told as well, in the folder that Codex has when it is run on no account: it is the reading of no account of the store.
    let own = folder("own-login");
    tells(&own, &[token_count(91.0, 77.0, 7200)]);
    assert_eq!(
        bars(&store, Product::Codex),
        [
            ("spare".to_string(), None, None),
            ("team".to_string(), Some(55), Some(31)),
            ("work".to_string(), Some(22), Some(8)),
        ],
        "each has its own; `spare` has none: no 0%, and neither the own login's 91 nor another account's"
    );
    assert_eq!(newest_codex(&own.join("sessions"), NOW).and_then(|told| told.five_hour).map(|window| window.used), Some(91.0), "the own login's reading is there, and is read where it is");
    let _ = fs::remove_dir_all(&store);
    let _ = fs::remove_dir_all(&own);
}

#[test]
fn a_fresh_zero_and_a_reading_that_is_over_are_told_apart_in_the_bars_of_every_account_of_either_agent() {
    let store = folder("zero-and-over");
    for product in [Product::Codex, Product::Claude] {
        let fresh = accounts::add_in(&store, product, "fresh", NOW).unwrap();
        let over = accounts::add_in(&store, product, "over", NOW).unwrap();
        match product {
            Product::Codex => {
                tells(&fresh.dir, &[token_count(0.0, 0.0, 7200)]);
                tells(&over.dir, &[token_count(40.0, 12.0, -1)]);
            }
            _ => {
                let window = |used: f32, resets_in: i64| Some(Window { used, resets_at: NOW + resets_in });
                save_claude(&fresh.dir, &Limits { pools: Vec::new(), five_hour: window(0.0, 7200), week: window(0.0, 7200), month: None, seen_at: NOW, plan: None }, NOW).unwrap();
                save_claude(&over.dir, &Limits { pools: Vec::new(), five_hour: window(40.0, -1), week: window(12.0, -1), month: None, seen_at: NOW - 100, plan: None }, NOW).unwrap();
            }
        }
        assert_eq!(
            bars(&store, product).into_iter().filter(|(name, ..)| name == "fresh" || name == "over").collect::<Vec<_>>(),
            [("fresh".to_string(), Some(0), Some(0)), ("over".to_string(), None, None)],
            "{product:?}: the window that was told at 0 is a 0%, and the ones that have reset are not one"
        );
    }
    let _ = fs::remove_dir_all(&store);
}

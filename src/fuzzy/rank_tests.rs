use super::*;

fn sample_paths(count: usize) -> Vec<String> {
    let words = [
        "workspace", "card", "files", "panel", "session", "palette", "theme", "chat", "rail", "tabs", "sidebar",
        "thumb", "far", "disk", "terminal",
    ];
    let mut seed: u64 = 19;
    let mut next = move |most: usize| {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as usize) % most
    };
    let mut paths: Vec<String> = (0..count)
        .map(|n| {
            format!(
                "crates/{}_{}/src/{}/{}_{}.rs",
                words[next(words.len())],
                next(40),
                words[next(words.len())],
                words[next(words.len())],
                n
            )
        })
        .collect();
    paths.push("src/workspace/card.rs".to_string());
    paths.push("src/palette/goto.rs".to_string());
    paths.push("src/disk.rs".to_string());
    paths.sort_unstable();
    paths
}

#[test]
fn a_longer_query_ranks_like_a_full_pass() {
    let paths = sample_paths(2_500);
    // Queries that grow, shrink, and change altogether.
    let queries = [
        "",
        "c",
        "ca",
        "car",
        "card",
        "card.",
        "card.r",
        "card.rs",
        "card",
        "ca",
        "w",
        "ws",
        "wsc",
        "workspace",
        "workspace/",
        "workspace/card",
        "workspace/card.rs",
        "workspace/c",
        "p",
        "pa",
        "pal",
        "palette",
        "palette/goto",
        "zzz_no_match",
        "zzz_no_match_more",
        "disk",
        "disk.rs",
        "",
    ];

    for most in [3usize, 60, usize::MAX] {
        let mut state: Option<(Vec<char>, Vec<usize>)> = None;
        let mut prev_letters: Vec<char> = Vec::new();
        let mut prev_count = usize::MAX;

        for query in queries {
            let narrowed = rank_paths_step(query, &paths, most, &mut state);
            let full = rank_paths_step(query, &paths, most, &mut None);
            assert_eq!(
                (narrowed.total, &narrowed.best),
                (full.total, &full.best),
                "query {query:?} (most={most}) must rank identically to a full pass"
            );

            let curr_letters = Wanted::new(query).letters;
            let curr_count = state.as_ref().map(|(_, m)| m.len()).unwrap_or(paths.len());
            if !prev_letters.is_empty()
                && curr_letters.len() > prev_letters.len()
                && curr_letters.starts_with(&prev_letters)
            {
                assert!(
                    curr_count <= prev_count,
                    "growing query {query:?} must narrow candidate set ({curr_count} <= {prev_count})"
                );
            }
            prev_letters = curr_letters;
            prev_count = curr_count;
        }
    }

    // Also exercise `rank_paths` directly through its thread-local cache on a sequence of growing/shrinking queries.
    for query in queries {
        let via_cache = rank_paths(query, &paths, 10);
        let full = rank_paths_step(query, &paths, 10, &mut None);
        assert_eq!(
            (via_cache.total, &via_cache.best),
            (full.total, &full.best),
            "rank_paths({query:?}) must match full pass"
        );
    }
}

use super::*;
use std::io::Write as _;

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let dir = std::env::temp_dir().join(format!("cursio-digest-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn past_for(product: Product, id: &str, path: &Path) -> Past {
    Past {
        product,
        id: id.to_string(),
        title: "session".to_string(),
        cwd: PathBuf::from("/w/app"),
        at: SystemTime::now(),
        file: Some(path.to_path_buf()),
        archived: false,
        named: false,
    }
}

fn reset_io_counters() {
    DIGEST_OPENS.with(|opens| opens.set(0));
    DIGEST_BYTES.with(|bytes| bytes.set(0));
}

fn io_counts() -> (usize, u64) {
    (DIGEST_OPENS.with(std::cell::Cell::get), DIGEST_BYTES.with(std::cell::Cell::get))
}

fn sample_session_bytes(product: Product) -> Vec<u8> {
    let mut lines = Vec::new();
    let pad = "x".repeat(480);
    match product {
        Product::Claude => {
            lines.push(format!(
                r#"{{"type":"user","cwd":"/w/app","message":{{"role":"user","content":"start {pad}"}}}}"#
            ));
            for turn in 0..16u64 {
                let model = if turn % 2 == 0 { "claude-sonnet-4-5" } else { "claude-opus-4-6" };
                let id = format!("msg_{turn}");
                // First streaming part of the same message id (overwritten by the final part below).
                lines.push(format!(
                    r#"{{"type":"assistant","message":{{"id":"{id}","model":"{model}","usage":{{"input_tokens":{},"cache_creation_input_tokens":5,"output_tokens":10,"cache_read_input_tokens":20}},"content":[{{"type":"text","text":"draft {turn} — {pad}"}}]}}}}"#,
                    100 + turn * 10
                ));
                // Final part for the same message id with multi-byte UTF-8 text.
                lines.push(format!(
                    r#"{{"type":"assistant","message":{{"id":"{id}","model":"{model}","usage":{{"input_tokens":{},"cache_creation_input_tokens":15,"output_tokens":{},"cache_read_input_tokens":40}},"content":[{{"type":"text","text":"Turn {turn} complete — 🦀 λ {pad}"}}]}}}}"#,
                    120 + turn * 10,
                    25 + turn * 3
                ));
                // Sidechain line whose words must not replace the main thread recap.
                lines.push(format!(
                    r#"{{"type":"assistant","isSidechain":true,"message":{{"id":"side_{turn}","model":"<synthetic>","usage":{{"input_tokens":3,"output_tokens":2}},"content":[{{"type":"text","text":"sidechain {turn}"}}]}}}}"#
                ));
            }
        }
        Product::Codex => {
            lines.push(format!(r#"{{"type":"session_meta","payload":{{"id":"cx1","cwd":"/w/app","pad":"{pad}"}}}}"#));
            let (mut inp, mut out, mut cached) = (0u64, 0u64, 0u64);
            for turn in 0..16u64 {
                let model = if turn % 2 == 0 { "gpt-5-codex" } else { "o3" };
                lines.push(format!(r#"{{"type":"turn_context","payload":{{"model":"{model}","pad":"{pad}"}}}}"#));
                inp += 200 + turn * 15;
                out += 35 + turn * 4;
                cached += 80 + turn * 5;
                lines.push(format!(
                    r#"{{"type":"event_msg","payload":{{"type":"token_count","info":{{"total_token_usage":{{"input_tokens":{inp},"cached_input_tokens":{cached},"output_tokens":{out}}}}}}}}}"#
                ));
                lines.push(format!(
                    r#"{{"type":"event_msg","payload":{{"type":"agent_message","message":"Codex step {turn} — 🦀 {pad}"}}}}"#
                ));
            }
        }
        Product::Omp | Product::Pi => {
            lines.push(r#"{"type":"session","id":"omp1","cwd":"/w/app"}"#.to_string());
            for turn in 0..16u64 {
                let model = if turn % 2 == 0 { "claude-sonnet-4-5" } else { "gemini-2.5-pro" };
                lines.push(format!(
                    r#"{{"type":"message","message":{{"role":"assistant","model":"{model}","usage":{{"input":{},"output":{},"cacheRead":{},"cacheWrite":10}},"content":[{{"type":"text","text":"Omp answer {turn} — 🦀 {pad}"}}]}}}}"#,
                    150 + turn * 12,
                    30 + turn * 5,
                    60 + turn * 6
                ));
            }
        }
        _ => unreachable!(),
    }
    let mut bytes = lines.join("\n").into_bytes();
    bytes.push(b'\n');
    assert!(bytes.len() > HEAD_CHECK * 2, "fixture must exceed two 4 KiB blocks: {}", bytes.len());
    bytes
}

#[test]
fn incremental_digest_matches_fresh_read_across_random_cuts_and_products() {
    let dir = temp_dir("random-cuts");
    for (idx, product) in [Product::Claude, Product::Codex, Product::Omp, Product::Pi].into_iter().enumerate() {
        let full = sample_session_bytes(product);
        for seed_step in 0..3u64 {
            let path = dir.join(format!("s_{idx}_{seed_step}.jsonl"));
            let past = past_for(product, &format!("s_{idx}_{seed_step}"), &path);
            let mut rng = 0x9e37_79b9_7f4a_7c15u64 ^ ((idx as u64 + 1) << 32) ^ (seed_step + 1);
            let mut cursor = 0usize;
            let mut file = File::create(&path).unwrap();
            while cursor < full.len() {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                let step = ((rng as usize) % 347) + 1;
                let end = (cursor + step).min(full.len());
                file.write_all(&full[cursor..end]).unwrap();
                file.flush().unwrap();
                cursor = end;

                let inc = digest(&past).expect("incremental digest");
                let fresh = digest_file(product, &path).expect("fresh digest from byte 0");
                assert_eq!(inc, fresh, "{product:?} seed={seed_step} at byte {cursor}/{}", full.len());
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn incomplete_last_line_does_not_advance_offset_until_newline_arrives() {
    let dir = temp_dir("incomplete-line");
    let path = dir.join("growing.jsonl");
    let past = past_for(Product::Omp, "growing", &path);
    let pad = "a".repeat(2600);
    let line1 = format!(
        r#"{{"type":"message","message":{{"role":"assistant","model":"m1","usage":{{"input":100,"output":10,"cacheRead":0,"cacheWrite":0}},"content":[{{"type":"text","text":"first {pad}"}}]}}}}"#
    );
    let line2 = format!(
        r#"{{"type":"message","message":{{"role":"assistant","model":"m1","usage":{{"input":200,"output":20,"cacheRead":0,"cacheWrite":0}},"content":[{{"type":"text","text":"second {pad}"}}]}}}}"#
    );
    let line3 = r#"{"type":"message","message":{"role":"assistant","model":"m2","usage":{"input":300,"output":30,"cacheRead":5,"cacheWrite":0},"content":[{"type":"text","text":"third — 🦀 finished"}]}}"#;
    let committed_prefix = format!("{line1}\n{line2}\n");
    assert!(committed_prefix.len() > HEAD_CHECK);

    // Cut line3 right in the middle of the 4-byte crab emoji `🦀` (0xF0 0x9F 0xA6 0x80).
    let crab_pos = line3.find('🦀').unwrap();
    let cut1 = &line3.as_bytes()[..crab_pos + 2];
    let cut2 = &line3.as_bytes()[crab_pos + 2..line3.len() - 4];
    let cut3 = &line3.as_bytes()[line3.len() - 4..];

    let mut file = File::create(&path).unwrap();
    file.write_all(committed_prefix.as_bytes()).unwrap();
    file.write_all(cut1).unwrap();
    file.flush().unwrap();

    let d1 = digest(&past).unwrap();
    assert_eq!(d1.usage, Some(Usage { fresh: 300, out: 30, cached: 0, ..Default::default() }));
    let saved_offset = digests().lock().unwrap().get(&path).unwrap().offset;
    assert_eq!(saved_offset, committed_prefix.len() as u64);

    // Append more of line3 still without a trailing newline: offset must remain at committed_prefix.len(),
    // and only the 4 KiB head + uncommitted tail bytes may be read from disk.
    file.write_all(cut2).unwrap();
    file.flush().unwrap();
    reset_io_counters();
    let d2 = digest(&past).unwrap();
    let (opens, bytes) = io_counts();
    assert_eq!(d2, d1);
    assert_eq!(opens, 1);
    assert_eq!(bytes, (HEAD_CHECK + cut1.len() + cut2.len()) as u64);
    assert_eq!(digests().lock().unwrap().get(&path).unwrap().offset, committed_prefix.len() as u64);

    // Now finish line3 with its newline: offset advances to the end of the file and line3 is folded cleanly.
    file.write_all(cut3).unwrap();
    file.write_all(b"\n").unwrap();
    file.flush().unwrap();
    reset_io_counters();
    let d3 = digest(&past).unwrap();
    let (opens, bytes) = io_counts();
    assert_eq!(opens, 1);
    assert_eq!(bytes, (HEAD_CHECK + line3.len() + 1) as u64);
    assert_eq!(d3.usage, Some(Usage { fresh: 600, out: 60, cached: 5, ..Default::default() }));
    assert_eq!(d3.recap.as_deref(), Some("third — 🦀 finished"));
    assert_eq!(d3, digest_file(Product::Omp, &path).unwrap());
    assert_eq!(digests().lock().unwrap().get(&path).unwrap().offset, std::fs::metadata(&path).unwrap().len());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn shorter_or_rewritten_head_re_reads_from_byte_zero() {
    let dir = temp_dir("rotated-or-truncated");
    let path = dir.join("session.jsonl");
    let past = past_for(Product::Claude, "session", &path);
    let pad = "p".repeat(2500);
    let initial = format!(
        concat!(
            r#"{{"type":"assistant","message":{{"id":"m1","model":"claude-sonnet-4-5","usage":{{"input_tokens":500,"output_tokens":50}},"content":[{{"type":"text","text":"one {pad}"}}]}}}}"#,
            "\n",
            r#"{{"type":"assistant","message":{{"id":"m2","model":"claude-sonnet-4-5","usage":{{"input_tokens":700,"output_tokens":70}},"content":[{{"type":"text","text":"two {pad}"}}]}}}}"#,
            "\n"
        ),
        pad = pad
    );
    std::fs::write(&path, &initial).unwrap();
    let first = digest(&past).unwrap();
    assert_eq!(first.usage, Some(Usage { fresh: 1200, out: 120, cached: 0, ..Default::default() }));

    // (b1) File is rotated/rewritten with a LARGER length (`new_len > old_len`) and a different head:
    // head_hash mismatch forces a seek to 0 and fresh fold.
    let big_pad = "q".repeat(6000);
    let rotated_larger = format!(
        r#"{{"type":"assistant","message":{{"id":"r1","model":"claude-opus-4-6","usage":{{"input_tokens":90,"output_tokens":9}},"content":[{{"type":"text","text":"rotated larger {big_pad}"}}]}}}}"#
    ) + "\n";
    assert!(rotated_larger.len() > initial.len());
    std::fs::write(&path, &rotated_larger).unwrap();
    let after_rotate = digest(&past).unwrap();
    assert_eq!(after_rotate.usage, Some(Usage { fresh: 90, out: 9, cached: 0, ..Default::default() }));
    assert_eq!(after_rotate, digest_file(Product::Claude, &path).unwrap());

    // (b2) File is truncated / replaced with a SHORTER file (`new_len < old_len`):
    // seeks to 0 and re-folds from start.
    let shorter = r#"{"type":"assistant","message":{"id":"s1","model":"claude-sonnet-4-5","usage":{"input_tokens":42,"output_tokens":7},"content":[{"type":"text","text":"short replacement"}]}}"#.to_string() + "\n";
    assert!(shorter.len() < rotated_larger.len());
    std::fs::write(&path, &shorter).unwrap();
    let after_truncate = digest(&past).unwrap();
    assert_eq!(after_truncate.usage, Some(Usage { fresh: 42, out: 7, cached: 0, ..Default::default() }));
    assert_eq!(after_truncate.recap.as_deref(), Some("short replacement"));
    assert_eq!(after_truncate, digest_file(Product::Claude, &path).unwrap());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn unchanged_file_returns_cached_digest_without_opening_it() {
    let dir = temp_dir("unchanged-cache");
    let path = dir.join("cached.jsonl");
    let past = past_for(Product::Codex, "cached", &path);
    let bytes = sample_session_bytes(Product::Codex);
    std::fs::write(&path, &bytes).unwrap();

    reset_io_counters();
    let first = digest(&past).unwrap();
    let (opens1, bytes1) = io_counts();
    assert_eq!(opens1, 1);
    assert_eq!(bytes1, bytes.len() as u64);

    // Calling `digest` again when neither `len` nor `mtime` changed does not open the file at all.
    reset_io_counters();
    let second = digest(&past).unwrap();
    let (opens2, bytes2) = io_counts();
    assert_eq!(opens2, 0);
    assert_eq!(bytes2, 0);
    assert_eq!(second, first);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn six_hundred_sessions_with_one_growing_reads_only_the_appended_tail() {
    let dir = temp_dir("six-hundred");
    let count = 600usize;
    let base_bytes = sample_session_bytes(Product::Omp);
    // Make the active session 0 a 320 KiB transcript (~32x the base fixture) to mirror a long active session.
    let active_initial: Vec<u8> = base_bytes.iter().copied().cycle().take(base_bytes.len() * 28).collect();
    let mut pasts = Vec::with_capacity(count);
    for idx in 0..count {
        let path = dir.join(format!("sess_{idx:03}.jsonl"));
        std::fs::write(&path, if idx == 0 { &active_initial } else { &base_bytes }).unwrap();
        pasts.push(past_for(Product::Omp, &format!("sess_{idx:03}"), &path));
    }

    // Measure full cold scan of all 600 sessions from byte 0.
    reset_io_counters();
    let cold_start = std::time::Instant::now();
    for past in &pasts {
        assert!(digest(past).is_some());
    }
    let cold_elapsed = cold_start.elapsed();
    let (cold_opens, cold_bytes) = io_counts();
    assert_eq!(cold_opens, count);
    assert_eq!(cold_bytes, (active_initial.len() + (count - 1) * base_bytes.len()) as u64);

    // Append one new assistant turn to session 0 while the other 599 sessions stay unchanged.
    let appended = r#"{"type":"message","message":{"role":"assistant","model":"claude-sonnet-4-5","usage":{"input":500,"output":80,"cacheRead":20,"cacheWrite":0},"content":[{"type":"text","text":"final incremental turn"}]}}"#.to_string() + "\n";
    let active_path = pasts[0].file.as_ref().unwrap().clone();
    {
        let mut growing = std::fs::OpenOptions::new().append(true).open(&active_path).unwrap();
        growing.write_all(appended.as_bytes()).unwrap();
        growing.flush().unwrap();
    }

    // Measure incremental poll across all 600 sessions (after).
    reset_io_counters();
    let warm_start = std::time::Instant::now();
    let mut updated_first = None;
    for (idx, past) in pasts.iter().enumerate() {
        let d = digest(past).unwrap();
        if idx == 0 {
            updated_first = Some(d);
        }
    }
    let warm_elapsed = warm_start.elapsed();
    let (warm_opens, warm_bytes) = io_counts();

    // Measure full re-read from byte 0 of the growing file (before: what `digest` did on every growth step).
    reset_io_counters();
    let before_single_start = std::time::Instant::now();
    let fresh_first = digest_file(Product::Omp, &active_path);
    let before_single_elapsed = before_single_start.elapsed();
    let (_, before_single_bytes) = io_counts();

    eprintln!(
        "BENCH_600: cold_600={cold_elapsed:?} ({cold_bytes} B, {cold_opens} opens) | before_growing_reread={before_single_elapsed:?} ({before_single_bytes} B) | after_600_poll={warm_elapsed:?} ({warm_bytes} B, {warm_opens} opens)"
    );

    // Only the 1 growing file is opened, and only its 4 KiB head + appended turn bytes are read.
    assert_eq!(warm_opens, 1);
    assert_eq!(warm_bytes, (HEAD_CHECK + appended.len()) as u64);
    assert!(warm_bytes * 50 < before_single_bytes, "warm_bytes={warm_bytes} vs before_single_bytes={before_single_bytes}");
    assert_eq!(updated_first, fresh_first);
    assert!(
        warm_elapsed < crate::testkit::slack_for(Duration::from_millis(500)),
        "incremental scan of 600 sessions took {warm_elapsed:?} (cold was {cold_elapsed:?})"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

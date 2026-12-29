//! What an agent says it wrote to the cache as ONE count, with no word of how long it is kept (omp and pi, dsh, a TSP usage report), is priced
//! as a write of five minutes (1.25 times the input) and not as plain input (b1446, after b1421 priced the two kinds of a Claude file apart);
//! what dsh says as a miss of the cache is no write.

use crate::pricing::cost_cents;
use crate::sessions::{Product, Usage};
use crate::thread_usage::{parse_usage_update, record_in, used_in_dir};
use crate::vendors::dsh::DshFold;
use crate::vendors::omp::OmpFold;
use serde_json::json;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

fn omp_message(model: &str, input: u64, output: u64, cache_read: u64, cache_write: u64) -> String {
    format!(
        r#"{{"type":"message","message":{{"role":"assistant","model":"{model}","content":[{{"type":"text","text":"ok"}}],"usage":{{"input":{input},"output":{output},"cacheRead":{cache_read},"cacheWrite":{cache_write}}}}}}}"#
    )
}

#[test]
fn what_omp_and_pi_say_they_wrote_to_the_cache_is_priced_as_a_write_of_five_minutes() {
    let mut fold = OmpFold::default();
    fold.fold_line(&omp_message("claude-sonnet-4-6", 1_000_000, 0, 0, 1_000_000));
    let (usage, models, _, _) = fold.snapshot();
    // The count of tokens is what it was, `fresh` holds the write; the write is one part of it.
    assert_eq!(usage, Some(Usage { fresh: 2_000_000, wrote_5m: 1_000_000, ..Default::default() }));
    assert_eq!(models.len(), 1);
    assert_eq!(models[0].usage.wrote_5m, 1_000_000, "the part is kept for the model too");
    // Sonnet 4.6 is $3 in a million: 1M given is 300 cents and 1M written for five minutes is 1.25 times that, 375. It was 600 (the write as input).
    assert_eq!(cost_cents("claude-sonnet-4-6", &models[0].usage), Some(675));

    // A message that wrote nothing is priced as it always was, and so is a model that has no write to say (OpenAI says none).
    let mut plain = OmpFold::default();
    plain.fold_line(&omp_message("gpt-5-codex", 800_000, 60_000, 4_000_000, 0));
    let (usage, models, _, _) = plain.snapshot();
    assert_eq!(usage, Some(Usage { fresh: 800_000, out: 60_000, cached: 4_000_000, ..Default::default() }));
    assert_eq!(cost_cents("gpt-5-codex", &models[0].usage), Some(210));
}

fn dsh_line(usage: &str) -> String {
    format!(
        r#"{{"type":"event","seq":3,"event":"assistant/message","data":{{"message":{{"role":"assistant","content":[{{"type":"text","text":"ok"}}],"usage":{usage}}}}}}}"#
    )
}

#[test]
fn what_dsh_says_it_wrote_to_the_cache_is_a_write_and_a_miss_of_the_cache_is_not() {
    let mut wrote = DshFold::default();
    wrote.line(&dsh_line(r#"{"input_tokens":1000,"output_tokens":10,"cache_creation_input_tokens":400}"#));
    assert_eq!(wrote.snapshot().0, Some(Usage { fresh: 1400, out: 10, wrote_5m: 400, ..Default::default() }));
    let mut named_otherwise = DshFold::default();
    named_otherwise.line(&dsh_line(r#"{"input_tokens":1000,"output_tokens":10,"cacheWrite":250}"#));
    assert_eq!(named_otherwise.snapshot().0.map(|usage| usage.wrote_5m), Some(250));

    // DeepSeek's own words: the part of a prompt that was not in the cache is input that was not read from it, and costs what input costs.
    let mut missed = DshFold::default();
    missed.line(&dsh_line(r#"{"prompt_tokens":2500,"prompt_cache_hit_tokens":500,"prompt_cache_miss_tokens":2000,"completion_tokens":400}"#));
    let usage = missed.snapshot().0.expect("the usage is folded");
    assert_eq!(usage.wrote_5m, 0, "a miss of the cache is no write to it");
}

fn tsp_update(input: u64, write: u64, output: u64) -> serde_json::Value {
    json!({"usage": {"input_tokens": input, "cache_write_tokens": write, "output_tokens": output, "cache_read_tokens": 5000}})
}

#[test]
fn what_a_usage_report_says_it_wrote_to_the_cache_is_kept_in_the_record_of_the_thread() {
    let (first, _) = parse_usage_update(&tsp_update(1000, 400, 10)).expect("a usage report");
    assert_eq!(first, Usage { fresh: 1400, out: 10, cached: 5000, wrote_5m: 400, ..Default::default() });

    // The report says what the Thread has used in all; the record keeps what each report added, the write with the rest.
    let dir = crate::atomic_file::kit::folder("usage-cache-writes");
    let (now, work) = (SystemTime::now(), Path::new("/work"));
    let mut prev = None;
    record_in(&dir, Product::Omp, "s1", work, Some("claude-sonnet-4-6"), first, 0, &mut prev, now);
    let (second, _) = parse_usage_update(&tsp_update(1500, 700, 30)).expect("a usage report");
    record_in(&dir, Product::Omp, "s1", work, Some("claude-sonnet-4-6"), second, 0, &mut prev, now);
    let used = used_in_dir(&dir, &[PathBuf::from("/work")], &HashSet::new(), now);
    assert_eq!(used.len(), 1);
    assert_eq!(used[0].usage, Usage { fresh: 2200, out: 30, cached: 5000, wrote_5m: 700, ..Default::default() });
    assert_eq!(used[0].models.len(), 1);
    assert_eq!(used[0].models[0].usage.wrote_5m, 700, "and for the model it was said of");
    let _ = std::fs::remove_dir_all(&dir);
}

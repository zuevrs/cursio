//! One amount of money reads the same wherever the window says it: in a Thread, on the Usage page, in the list of models and in the budget of a Task.

use super::spent_said;
use crate::chat::Cost;
use crate::sessions::Kinds;

#[test]
fn an_amount_reads_the_same_in_a_thread_on_the_usage_page_and_in_a_task_budget() {
    let config = crate::config::Config::default();
    for cents in [42_u64, 1_420, 9_999, 10_000, 12_840, 123_457, 128_400, 9_876_543] {
        let thread = Cost { amount: cents as f64 / 100.0, currency: "USD".into() }.words().expect("a cost");
        // The page says the tokens first and the money after a dot; a Task's budget counts nanodollars.
        let page = spent_said(&config, &Kinds { omp_cost_nanos: cents * 10_000_000, ..Kinds::default() });
        assert!(page.ends_with(&format!(" \u{b7} {thread}")), "{cents} cents: the page says {page}, a Thread says {thread}");
        assert_eq!(crate::task_budget::spent_said(cents * 10_000_000), thread, "{cents} cents, a budget");
        assert_eq!(crate::pricing::cost_said(cents), thread, "{cents} cents, the models");
        assert_eq!(Cost::dollars(cents as f64 / 100.0).as_deref(), Some(thread.as_str()), "{cents} cents, the rail");
    }
}

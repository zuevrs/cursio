//! A shell can return zero even when a test runner reported a failure or ran nothing.

#[derive(Default)]
pub(super) struct Tests {
    failed: bool,
    passed: bool,
    empty: bool,
}

impl Tests {
    pub(super) fn read(&mut self, output: &str) {
        for line in output.lines().map(str::trim) {
            if line.starts_with("test result: FAILED") || line.starts_with("FAIL\t") {
                self.failed = true;
            }
            if line.starts_with("No tests found") || line.starts_with("No tests were found")
                || line.starts_with("no tests ran") || line.starts_with("No tests collected") || line.starts_with("no tests collected")
                || line.starts_with("Ran 0 tests") || line.starts_with("No test suites found")
                || line.ends_with("[no test files]") {
                self.empty = true;
            }
            // With pytest -q there may be no surrounding banner.
            let totals = line.split_once(" in ").and_then(|(counts, duration)| {
                let seconds = duration.split_whitespace().next()?.strip_suffix('s')?;
                seconds.parse::<f64>().ok()?;
                counts.split_whitespace().next()?.parse::<usize>().ok()?;
                Some(counts)
            });
            let summary = line.strip_prefix("test result: ok.")
                .or_else(|| line.strip_prefix("Tests:"))
                .or_else(|| line.strip_prefix("Tests  "))
                .or_else(|| line.strip_prefix("==="))
                .or(totals);
            let Some(summary) = summary else { continue };
            let mut count = None;
            for word in summary.split_whitespace() {
                let number = count.take();
                match word.trim_end_matches([',', ';', '.']) {
                    "failed" if number.is_some_and(|n| n > 0) => self.failed = true,
                    "passed" if number == Some(0) => self.empty = true,
                    "passed" if number.is_some() => self.passed = true,
                    "skipped" | "ignored" if number.is_some_and(|n| n > 0) => self.empty = true,
                    "no" => count = Some(0),
                    "tests" if number == Some(0) => self.empty = true,
                    _ => count = word.parse::<usize>().ok(),
                }
            }
        }
    }

    pub(super) fn failed(&self) -> bool {
        self.failed
    }

    pub(super) fn skipped(&self) -> bool {
        self.empty && !self.passed && !self.failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_targets_do_not_hide_executed_tests_or_failures() {
        let mut tests = Tests::default();
        tests.read("test result: ok. 0 passed; 0 failed; 1 ignored");
        assert!(tests.skipped());
        tests.read("test result: ok. 2 passed; 0 failed; 0 ignored");
        assert!(!tests.skipped() && !tests.failed());
        tests.read("test result: FAILED. 0 passed; 1 failed");
        tests.read("test result: ok. 3 passed; 0 failed");
        assert!(tests.failed());
    }

    #[test]
    fn runner_totals_are_distinct_from_ordinary_output() {
        for line in ["Tests: 3 skipped, 3 total", "=== 4 skipped in 0.02s ===", "No tests found, exiting with code 0", "=== no tests ran ===", "2 skipped in 0.02s", "Ran 0 tests in 0.000s"] {
            let mut tests = Tests::default();
            tests.read(line);
            assert!(tests.skipped(), "{line}");
        }
        let mut tests = Tests::default();
        tests.read("fixture: 2 failed\n=== 2 passed in 1s ===");
        assert!(!tests.failed() && !tests.skipped());
        tests.read("Tests: 1 failed, 2 passed, 3 total");
        assert!(tests.failed());
    }
}

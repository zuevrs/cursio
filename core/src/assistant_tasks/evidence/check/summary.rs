//! A shell can return zero even when a test runner reported a failure or ran nothing.

#[derive(Default)]
pub(super) struct Tests {
    failed: bool,
    passed: bool,
    empty: bool,
    omitted: bool,
    ran: Option<usize>,
}

// Runner colors often separate the count from its label. Keep plain output borrowed.
fn strip_colors(line: &str) -> std::borrow::Cow<'_, str> {
    if !line.contains("\x1b[") {
        return line.into();
    }
    let mut clean = String::new();
    let mut rest = line;
    while let Some((before, after)) = rest.split_once("\x1b[") {
        clean.push_str(before);
        rest = after.trim_start_matches(|c: char| c.is_ascii_digit() || c == ';');
        rest = rest.strip_prefix('m').unwrap_or(rest);
    }
    clean.push_str(rest);
    clean.into()
}

impl Tests {
    pub(super) fn read(&mut self, output: &str) {
        for raw in output.lines() {
            let clean = strip_colors(raw);
            let line = clean.trim();
            if let Some(after) = line.strip_prefix("OK (skipped=")
                && let Some(n) = after.strip_suffix(')').and_then(|n| n.parse::<usize>().ok())
                && n > 0
            {
                self.omitted = true;
                self.passed |= self.ran.is_some_and(|ran| ran > n);
            }
            if let Some(totals) = line.strip_prefix("Tests run: ") {
                let mut skipped = 0;
                for part in totals.split(',').skip(1) {
                    let Some((label, value)) = part.trim().split_once(':') else { continue };
                    let Some(count) = value.split_whitespace().next().and_then(|n| n.parse::<usize>().ok()) else { continue };
                    match label {
                        "Failures" | "Errors" if count > 0 => self.failed = true,
                        "Skipped" => skipped = count,
                        _ => {}
                    }
                }
                if let Some(ran) = totals.split(',').next().and_then(|n| n.parse::<usize>().ok()) {
                    self.empty |= ran == 0;
                    self.passed |= ran > skipped;
                    self.omitted |= skipped > 0;
                }
            }
            if line == "FAIL" || line.starts_with("FAILED (") || line.starts_with("FAIL: ") || line.starts_with("ERROR: test_")
                || line.starts_with("FAIL ") || line.starts_with("--- FAIL:") {
                self.failed = true;
            }
            if line.ends_with("[no tests to run]") {
                self.empty = true;
            }
            if let Some(after) = line.strip_prefix("Ran ") {
                self.ran = after.split_whitespace().next().and_then(|n| n.parse().ok());
            }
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
                .or_else(|| line.strip_prefix("Test Suites:"))
                .or_else(|| line.strip_prefix("Tests:"))
                .or_else(|| line.strip_prefix("Tests  "))
                .or_else(|| line.strip_prefix("==="))
                .or(totals);
            let Some(summary) = summary else { continue };
            let mut count = None;
            let mut positive = false;
            for word in summary.split_whitespace() {
                let number = count.take();
                match word.trim_end_matches([',', ';', '.']) {
                    "failed" | "error" | "errors" if number.is_some_and(|n| n > 0) => self.failed = true,
                    "passed" if number == Some(0) => self.empty = true,
                    "passed" if number.is_some() => positive = true,
                    "skipped" | "ignored" | "pending" | "todo" | "xfailed" | "deselected" | "filtered" if number.is_some_and(|n| n > 0) => self.omitted = true,
                    "no" => count = Some(0),
                    "tests" if number == Some(0) => self.empty = true,
                    _ => count = word.parse::<usize>().ok(),
                }
            }
            self.passed |= positive;
        }
    }

    pub(super) fn finish(&self, zero: bool, uncertain: bool) -> super::Ended {
        use super::Ended;
        if self.failed() {
            Ended::Failed
        } else if uncertain || self.partial() {
            Ended::Unsaid
        } else if self.skipped() {
            Ended::Skipped
        } else if zero {
            Ended::Zero
        } else {
            Ended::NoCode
        }
    }

    fn partial(&self) -> bool {
        self.omitted && self.passed && !self.failed
    }

    fn failed(&self) -> bool {
        self.failed
    }

    fn skipped(&self) -> bool {
        (self.empty || self.omitted) && !self.passed && !self.failed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masked_exit_codes_do_not_hide_runner_errors_or_skips() {
        for output in ["=== 1 passed, 1 error in 0.3s ===", "\x1b[31mTests: \x1b[1m2 failed\x1b[0m", "Ran 2 tests in 0.1s\nFAILED (errors=1)", "--- FAIL: TestRead"] {
            let mut tests = Tests::default();
            tests.read(output);
            assert!(tests.failed() && !tests.skipped());
        }
        let mut tests = Tests::default();
        tests.read("Ran 2 tests in 0.1s\nOK (skipped=2)");
        assert!(tests.skipped());
        let mut mixed = Tests::default();
        mixed.read("Ran 3 tests in 0.1s\nOK (skipped=2)");
        assert!(mixed.partial() && !mixed.skipped() && !mixed.failed());
    }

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
    fn incomplete_runs_are_neither_green_nor_failed() {
        for line in ["Tests run: 6, Failures: 0, Errors: 0, Skipped: 2", "Tests: 2 passed, 1 skipped", "3 passed, 2 deselected in 0.21s", "test result: ok. 8 passed; 0 failed; 0 ignored; 1 filtered out"] {
            let mut tests = Tests::default();
            tests.read(line);
            assert!(tests.partial() && !tests.skipped() && !tests.failed(), "{line}");
        }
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

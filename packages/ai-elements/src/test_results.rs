// SPDX-License-Identifier: Apache-2.0
//! Test Results (PRD 2.0 §19.1, Issue #442): a test runner's output read
//! into counts and cases, drawn as a summary with the failures first.
//! Recognised runners: `cargo test`, `cargo nextest`, Jest, Vitest,
//! pytest and `go test`.

use components::icon::{Icon, IconType};
use dioxus::prelude::*;

use crate::i18n::{t, tn};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseStatus {
    Passed,
    Failed,
    Skipped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TestCase {
    pub name: String,
    pub status: CaseStatus,
}

/// What a test run came to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TestSummary {
    pub passed: u32,
    pub failed: u32,
    pub skipped: u32,
    /// The cases the output names, failures first.
    pub cases: Vec<TestCase>,
}

impl TestSummary {
    pub fn total(&self) -> u32 {
        self.passed + self.failed + self.skipped
    }
}

/// The number just before `word` in `line` ("3 passed" → 3).
fn count_before(line: &str, word: &str) -> Option<u32> {
    let at = line.find(word)?;
    line[..at]
        .trim_end()
        .rsplit(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|digits| digits.parse().ok())
}

/// Adds the counts of one summary line, when it is one.
fn read_counts(line: &str, sum: &mut TestSummary) -> bool {
    let line = line.trim();
    let cargo = line.starts_with("test result:");
    let nextest = line.starts_with("Summary [") || line.contains(" tests run:");
    let jest = line.starts_with("Tests:") || line.starts_with("Tests ");
    let pytest = line.starts_with('=')
        && line.ends_with('=')
        && (line.contains(" passed") || line.contains(" failed"));
    if !(cargo || nextest || jest || pytest) {
        return false;
    }
    let get = |word: &str| count_before(line, word).unwrap_or(0);
    let skipped = get(" skipped") + get(" ignored") + get(" todo");
    if cargo {
        sum.passed += get(" passed");
        sum.failed += get(" failed");
        sum.skipped += skipped;
    } else {
        sum.passed = get(" passed");
        sum.failed = get(" failed") + get(" error");
        sum.skipped = skipped;
    }
    true
}

/// A case line, when it is one.
fn read_case(line: &str) -> Option<TestCase> {
    let trimmed = line.trim();
    let case = |name: &str, status| {
        Some(TestCase {
            name: name.trim().to_owned(),
            status,
        })
    };
    // cargo test: `test path::name ... ok`
    if let Some(rest) = trimmed.strip_prefix("test ")
        && let Some((name, outcome)) = rest.rsplit_once(" ... ")
    {
        return match outcome.trim() {
            "ok" => case(name, CaseStatus::Passed),
            "FAILED" => case(name, CaseStatus::Failed),
            "ignored" => case(name, CaseStatus::Skipped),
            _ => None,
        };
    }
    // nextest: `PASS [   0.005s] crate path::name`
    for (prefix, status) in [
        ("PASS [", CaseStatus::Passed),
        ("FAIL [", CaseStatus::Failed),
        ("SKIP [", CaseStatus::Skipped),
    ] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            let name = rest.split_once(']').map_or(rest, |(_, name)| name);
            let name = name.trim_start_matches(|c: char| {
                c == '(' || c.is_ascii_digit() || c == '/' || c == ')' || c == ' '
            });
            return case(name, status);
        }
    }
    // go test: `--- PASS: TestName (0.00s)`
    for (prefix, status) in [
        ("--- PASS: ", CaseStatus::Passed),
        ("--- FAIL: ", CaseStatus::Failed),
        ("--- SKIP: ", CaseStatus::Skipped),
    ] {
        if let Some(rest) = trimmed.strip_prefix(prefix) {
            return case(rest.split(" (").next().unwrap_or(rest), status);
        }
    }
    // Jest and Vitest: `✓ name (3 ms)`, `✕ name`, `× name`, `○ skipped name`
    for (mark, status) in [
        ('✓', CaseStatus::Passed),
        ('✔', CaseStatus::Passed),
        ('✕', CaseStatus::Failed),
        ('×', CaseStatus::Failed),
        ('✗', CaseStatus::Failed),
        ('○', CaseStatus::Skipped),
        ('↓', CaseStatus::Skipped),
    ] {
        if let Some(rest) = trimmed.strip_prefix(mark) {
            let name = rest.trim().trim_start_matches("skipped ");
            let name = match name.rfind(" (") {
                Some(at) if name.ends_with(')') => &name[..at],
                _ => name,
            };
            return case(name, status);
        }
    }
    // pytest -v: `tests/test_a.py::test_one PASSED [ 50%]`
    if trimmed.contains("::") {
        for (word, status) in [
            (" PASSED", CaseStatus::Passed),
            (" FAILED", CaseStatus::Failed),
            (" SKIPPED", CaseStatus::Skipped),
            (" ERROR", CaseStatus::Failed),
        ] {
            if let Some(at) = trimmed.find(word) {
                return case(&trimmed[..at], status);
            }
        }
    }
    None
}

/// A test run read from `output`, or `None` when it does not look like one.
pub fn parse(output: &str) -> Option<TestSummary> {
    let mut sum = TestSummary::default();
    let mut counted = false;
    let mut go_package = (0u32, 0u32);
    for line in output.lines() {
        let line = crate::ansi::strip_ansi(line);
        if read_counts(&line, &mut sum) {
            counted = true;
            continue;
        }
        let trimmed = line.trim_start();
        if trimmed.starts_with("ok  \t") || trimmed.starts_with("ok  ") && trimmed.contains('\t') {
            go_package.0 += 1;
        } else if trimmed.starts_with("FAIL\t") {
            go_package.1 += 1;
        }
        if let Some(case) = read_case(&line) {
            sum.cases.push(case);
        }
    }
    if !counted {
        if sum.cases.len() < 2 && go_package == (0, 0) {
            return None;
        }
        for case in &sum.cases {
            match case.status {
                CaseStatus::Passed => sum.passed += 1,
                CaseStatus::Failed => sum.failed += 1,
                CaseStatus::Skipped => sum.skipped += 1,
            }
        }
        if sum.cases.is_empty() {
            sum.passed = go_package.0;
            sum.failed = go_package.1;
        }
    }
    sum.cases.sort_by_key(|case| match case.status {
        CaseStatus::Failed => 0,
        CaseStatus::Skipped => 1,
        CaseStatus::Passed => 2,
    });
    (sum.total() > 0).then_some(sum)
}

/// Most passing cases listed; the counts still say how many there were.
const SHOWN_PASSES: usize = 10;

#[component]
pub fn TestResults(summary: TestSummary) -> Element {
    let failed = summary.failed > 0;
    let heading = if failed {
        tn(
            "aiElements.testResults.failed",
            i64::from(summary.failed),
            &[],
        )
    } else {
        tn(
            "aiElements.testResults.passed",
            i64::from(summary.passed),
            &[],
        )
    };
    let counts = [
        (
            summary.passed,
            "aiElements.testResults.passedCount",
            "text-green-600 dark:text-green-400",
        ),
        (
            summary.failed,
            "aiElements.testResults.failedCount",
            "text-destructive",
        ),
        (
            summary.skipped,
            "aiElements.testResults.skippedCount",
            "text-muted-foreground",
        ),
    ];
    let mut passes = 0usize;
    let cases: Vec<TestCase> = summary
        .cases
        .iter()
        .filter(|case| {
            if case.status == CaseStatus::Passed {
                passes += 1;
                passes <= SHOWN_PASSES
            } else {
                true
            }
        })
        .cloned()
        .collect();
    rsx! {
        div {
            "data-slot": "test-results",
            role: "group",
            aria_label: "{heading}",
            class: "flex flex-col gap-2 rounded-2xl border px-3.5 py-2.5 text-xs",
            div { class: "flex items-center gap-2",
                Icon {
                    icon: if failed { IconType::CircleX } else { IconType::CircleCheck },
                    class: if failed { "size-4 text-destructive" } else { "size-4 text-green-600 dark:text-green-400" },
                }
                span { class: "font-medium", "{heading}" }
                div { class: "ml-auto flex gap-2",
                    for (count, key, class) in counts {
                        if count > 0 {
                            span { key: "{key}", class, {tn(key, i64::from(count), &[])} }
                        }
                    }
                }
            }
            if !cases.is_empty() {
                ul { class: "flex max-h-48 flex-col gap-0.5 overflow-auto font-mono text-[11px]",
                    for (i, case) in cases.into_iter().enumerate() {
                        li {
                            key: "{i}",
                            "data-status": match case.status { CaseStatus::Passed => "passed", CaseStatus::Failed => "failed", CaseStatus::Skipped => "skipped" },
                            class: "flex items-center gap-1.5",
                            Icon {
                                icon: match case.status { CaseStatus::Passed => IconType::Check, CaseStatus::Failed => IconType::X, CaseStatus::Skipped => IconType::Circle },
                                class: match case.status { CaseStatus::Passed => "size-3 shrink-0 text-green-600 dark:text-green-400", CaseStatus::Failed => "size-3 shrink-0 text-destructive", CaseStatus::Skipped => "size-3 shrink-0 text-muted-foreground" },
                            }
                            span { class: "truncate", "{case.name}" }
                        }
                    }
                }
            }
            if summary.cases.is_empty() && summary.total() > 0 {
                p { class: "text-muted-foreground", {t("aiElements.testResults.noCases")} }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_test_output_is_counted_with_its_cases() {
        let out = "running 3 tests\ntest a::one ... ok\ntest a::two ... FAILED\ntest a::three ... ignored\n\ntest result: FAILED. 1 passed; 1 failed; 1 ignored; 0 measured; 0 filtered out\n";
        let sum = parse(out).unwrap();
        assert_eq!((sum.passed, sum.failed, sum.skipped), (1, 1, 1));
        assert_eq!(
            sum.cases[0],
            TestCase {
                name: "a::two".into(),
                status: CaseStatus::Failed
            }
        );
    }

    #[test]
    fn several_cargo_test_binaries_add_up() {
        let out = "test result: ok. 4 passed; 0 failed; 0 ignored\ntest result: ok. 2 passed; 0 failed; 1 ignored\n";
        let sum = parse(out).unwrap();
        assert_eq!((sum.passed, sum.failed, sum.skipped), (6, 0, 1));
    }

    #[test]
    fn nextest_output_is_read() {
        let out = "        PASS [   0.005s] (1/3) transport host::tests::reads\n        FAIL [   0.010s] (2/3) transport host::tests::breaks\n     Summary [   0.2s] 3 tests run: 2 passed, 1 failed, 0 skipped\n";
        let sum = parse(out).unwrap();
        assert_eq!((sum.passed, sum.failed), (2, 1));
        assert_eq!(sum.cases[0].name, "transport host::tests::breaks");
    }

    #[test]
    fn jest_and_vitest_output_is_read() {
        let jest = "PASS src/a.test.ts\n  ✓ adds (3 ms)\n  ✕ subtracts (1 ms)\nTests:       1 failed, 1 passed, 2 total\n";
        let sum = parse(jest).unwrap();
        assert_eq!((sum.passed, sum.failed), (1, 1));
        assert_eq!(sum.cases[0].name, "subtracts");
        let vitest = " ✓ src/a.test.ts (2 tests) 4ms\n Test Files  1 passed (1)\n      Tests  2 passed (2)\n";
        assert_eq!(parse(vitest).unwrap().passed, 2);
    }

    #[test]
    fn pytest_and_go_output_is_read() {
        let pytest = "tests/test_a.py::test_one PASSED [ 50%]\ntests/test_a.py::test_two FAILED [100%]\n===== 1 failed, 1 passed in 0.12s =====\n";
        let sum = parse(pytest).unwrap();
        assert_eq!((sum.passed, sum.failed), (1, 1));
        assert_eq!(sum.cases[0].name, "tests/test_a.py::test_two");
        let go = "=== RUN   TestA\n--- PASS: TestA (0.00s)\n=== RUN   TestB\n--- FAIL: TestB (0.01s)\nFAIL\nFAIL\texample.com/x\t0.02s\n";
        let sum = parse(go).unwrap();
        assert_eq!((sum.passed, sum.failed), (1, 1));
    }

    #[test]
    fn other_output_is_not_a_test_run() {
        assert_eq!(parse("Compiling foo v0.1.0\nFinished dev profile"), None);
        assert_eq!(parse("test result: ok. 0 passed; 0 failed"), None);
        assert_eq!(parse(""), None);
    }
}

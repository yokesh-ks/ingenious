# Spec-driven development

How Ingenious turns a spec into verified code. The practice has four steps:
write the spec, write a failing test per rule, review the plan against the
spec, then verify with real command output. Each step maps to a principle in
[`AGENTS.md`](../../AGENTS.md) and to a skill that already exists.

## Why

A one-sentence prompt can produce thousands of lines and a green test suite
that still misses the rules that mattered. Passing tests only prove what the
tests ask. The loop below puts the rules first, so tests, plan and
verification all answer to the same list.

Reference implementation: the walkthrough in
[What is Spec-Driven Development?](https://theaiengineer.substack.com/p/what-is-spec-driven-development).
It builds an LLM gateway from a one-sentence prompt: 2,043 lines and 19
passing tests that missed critical cache rules. A plan review caught the
gap, including a bug no test found.

## The loop

| Step | What you do | Principle | Ingenious skill or workflow |
| --- | --- | --- | --- |
| 1. Spec | Write numbered rules and acceptance criteria before any code. | II. Spec before code | `pdd` and `code-task-generator` in `agent-sop`; `grilling` to settle open decisions |
| 2. Tests | Write one failing test per spec rule. Watch each fail for the right reason. | II, III | `tdd` and `code-assist` in `agent-sop` |
| 3. Plan review | Read the agent's plan against the spec before it writes code. Fix gaps in the plan, not in the code. | III. Evidence over claims | `plan-analysis`; `change-review` for a second reader |
| 4. Verify | Run the checks and show their output against each rule. | III | `verify-before-done`; `pr-gate` |

### 1. Spec

Number every rule so a test, a plan line and a check can each cite it. A
rule states observable behaviour, not an implementation. For product work the
spec traces to a section of `docs/PRD.md` (Principle I) and lives in `pdd`
output under `output/planning/` or in a GitHub issue with steps and acceptance
criteria (Principle II).

### 2. Tests

Write one failing test per rule and name the test after the rule. A rule with
no test is either untestable (rewrite it) or not yet understood (go back to
step 1). Do not weaken or delete a test to make it pass.

### 3. Plan review

Before any code, compare the plan with the spec rule by rule. Look for rules
the plan skips, steps no rule asks for, and rules that conflict. This is
cheaper than finding the same gap in a diff, and it catches faults a test
cannot, such as a rule nobody wrote a test for.

### 4. Verify

Run the commands and report their output next to each rule. "Done" without
output is a claim, not evidence (Principle III). When a check does not exist or
was skipped, say so.

## What enforces it today

- `verify-before-done` requires fresh command output before a completion
  claim, and the Stop hook in
  [`agent-hooks.md`](agent-hooks.md#verify-gate-stop-hook) blocks a stop when
  no verification evidence is found.
- The `commit-msg` and `pre-commit` git hooks and the CI checks in
  [`AGENTS.md`](../../AGENTS.md) block malformed commits, secrets and drift.

No hook stops an agent from editing tests, or from changing test
configuration outside a `tests/` folder, to turn a run green. Today that
guard is the review in step 3 and the human review of the PR (Principle IV).
A hook for it would be new process tooling and needs its own GitHub issue.

## Related

- [`feature-delivery.md`](../feature-delivery.md): the staged flow these four
  steps sit inside.
- [`working-agreements.md`](working-agreements.md): who reviews what.

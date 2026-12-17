# Security Hub

The Security page (PRD 2.0 §13) keeps what scans and connected tools find
about your repositories. It has eight sections, each at its own address:

| Section | Address | What it holds |
| --- | --- | --- |
| Overview | `/security` or `/security/overview` | Open findings and threats by severity, and the scans |
| Findings | `/security/findings` | Vulnerabilities, leaked secrets and risky code |
| Threats | `/security/threats` | Weaknesses an attacker could use, red-team results included |
| Red Teaming | `/security/red-teaming` | Approved adversarial simulations, run in a sandbox |
| Security Bot | `/security/security-bot` | A chat for triage, questions and fixes you approve |
| Connections | `/security/connections` | External security tools |
| Scans | `/security/scans` | Dependency, secret and code scans |
| Sessions | `/security/sessions` | Scan and fix sessions, with their pull requests |

An address the page does not know opens the Overview. Until a section has
something to show, it says what will appear there.

## Overview

`GET /api/security/overview` answers the counts the Overview shows:

- `findings` and `threats`: open ones by severity (`critical`, `high`,
  `medium`, `low`, `info`). Dismissed findings and false positives are
  not counted.
- `scans`, `running` (queued or running) and `last_scan_at`.

## Findings model

Every scanner writes findings in one model (`security_findings`): the
repository, the scanner, a fingerprint that makes it the same finding on
the next scan, its kind (`finding` or `threat`), severity, title and
detail, and where they apply the package, version, advisory, fix, path and
line. A finding reported again is updated and keeps its status, so one you
dismissed stays dismissed.

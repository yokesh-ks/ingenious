# 0016. Rename the product to Ingenious

- **Status:** Proposed
- **Date:** 2026-12-02
- **PRD:** §1 Summary, §6.1 Agent, §6.1 Headless mode, §6.2 `npx` launch, §8 Architecture, §11 Q1, §12 Glossary

## Context

The vision grew from a coding harness into AI teammates, so the product needs
one name that covers everything a user or contributor meets: the PRD, the web
UI, the `npx` command, the server binary, its settings and the GitHub
repository. "Forge" is overloaded in developer tooling (a "software forge" is
a code-hosting site) and points users the wrong way. Nothing is released yet,
so renaming now costs no user migration; after the first npm publish the
package name is fixed.

The maintainer set out this decision in issue
[#287](https://github.com/yokesh-ks/ingenious-forge/issues/287).

## Decision

Rename the product to **Ingenious** under the **Ingenious Clan** brand
(`ingeniousclan.com`), with no sub-products. Apply the naming set below to the
PRD, principles, docs, skills, hooks, web UI, server, launcher, GitHub
labels, templates, open issues and the repository name.

| Thing | Old | New |
|---|---|---|
| Brand / domain | Ingenious Forge | Ingenious Clan, `ingeniousclan.com` |
| Product name in docs and UI | Forge | Ingenious |
| GitHub repo | `yokesh-ks/ingenious-forge` | `yokesh-ks/ingenious` |
| npm package / command | `ingenious-forge` / `npx ingenious-forge` | `ingenious` / `npx ingenious` |
| npm scope | — | `@ingeniousclan` (reserved for later packages) |
| Headless command | `forge exec` | `ingenious exec` (settles PRD Q1) |
| Server crate / binary | `forge-server` | `ingenious-server` |
| Default database | `forge.db` | `ingenious.db` (an existing `forge.db` still opens) |
| Environment variables | `FORGE_*` | `INGENIOUS_*` |
| Shell helpers in `.githooks/lib` | `forge_*` | `ig_*` |
| Sub-brands | Forge Agent, Forge Web UI, Forge Board, "Ingenious Forge" as a module | None: Agent, Web UI, Board |

## Alternatives considered

### Keep Forge as a sub-brand under Ingenious Clan

- Pros: keeps continuity with existing docs, issues and the repository name.
- Cons: "Forge" remains user-facing where the product should say Ingenious; two brand names dilute the product; `forge exec` and `npx ingenious-forge` keep the old name in the user's hands.
- Rejected because: the product needs one name everywhere, and "Forge" is overloaded in developer tooling.

### `ingenious-clan` as the npm package

- Pros: matches the GitHub organisation name `ingeniousclan`.
- Cons: `npx ingenious-clan` is awkward to type and say; the hyphenated form diverges from the brand `Ingenious Clan`.
- Rejected because: the command should be short and memorable — `npx ingenious`.

### An `ingeniousclan` GitHub organisation

- Pros: groups all Ingenious Clan packages under one owner.
- Cons: creates a new organisation to administer; the repository can stay on `yokesh-ks` with the `@ingeniousclan` npm scope reserved for later.
- Rejected because: scope can be reserved without moving the repository; the rename is already large enough without an organisation migration.

## Consequences

- Good: one product name everywhere; `git grep -i forge` returns nothing outside allowlisted historical records; PRD §11 Q1 is settled.
- Bad: every doc, skill, hook, script, label, template, issue, the server binary, the database, environment variables and the repository URL must change; existing `forge.db` files need a one-time migration.
- Follow-up: apply the naming set in #290–#301 in build order; #289 is blocked on nothing, #290–#299 are blocked by #289 or #294, #300–#301 are last.

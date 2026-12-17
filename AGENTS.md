# Ingenious — Agent Guidance

## Project overview

Ingenious is a web-native coding harness (Agent, web platform and
board). The repository holds a working implementation: a Rust backend
(`server/`) that runs an agent over a local project, and a React web UI
(`apps/web/`) with the session view, workspace panel, and Trajectory and
Statistics tabs. The React UI is being replaced by one Pure-Rust Dioxus UI
for desktop and web in `apps/ui/` (Epic #615, ADR
[0025](docs/decisions/0025-build-desktop-and-web-from-one-dioxus-ui-with-vendored-rust-ui.md)). It is pre-release. The PRD is Draft v2.0: Part I is
Ingenious 2.0 (nine SideRail features, packages, and desktop, Android,
Chrome extension and website surfaces, tracked by Epic #399 on the branch
`epic/ingenious-2.0`), and Appendix A keeps the first-release
requirements. `docs/ROADMAP.md` tracks Phases 0 and 1 mostly closed and
the npm release not yet published.

## Principles

These rules apply to every plan, design and change. Breaking one is a
defect. Each one is worded so that a reviewer can answer "does this change
violate principle N?" with yes or no.

**I. PRD is the source of truth.**
- Every Ingenious product feature MUST trace to a section of `docs/PRD.md`.
- A change that adds, removes or reshapes scope MUST update the PRD first,
  in the same change or an earlier one.
- Development-process tooling (skills, git and agent hooks, CI, `scripts/`
  and `docs/process/`) is not a product feature. It MUST trace to a GitHub
  issue instead, and MUST NOT be added to the PRD.
- Ingenious MUST ship as one local host with one shared Pure-Rust UI
  that builds as both the desktop app and the web app. The desktop app
  runs or connects to a local host; the web app is served by a paired
  host. The other delivery surfaces are only those that `docs/PRD.md`
  names: the Android app, the Chrome extension and the marketing website.
  Each one MUST talk to the same host through the same versioned protocol
  and MUST NOT carry product logic the host lacks.
- The desktop and web apps MUST NOT fork their views per platform.
  Platform differences MUST go through platform capability traits.
- Plans MUST NOT add a terminal UI or an editor extension as a delivery
  surface. `ingenious exec` stays only as a headless entry point for automation.

*Reason:* one document settles scope arguments, so work does not drift.

**II. Spec before code.**
- Application code, meaning code that ships in the Ingenious product, MUST NOT
  be written without an approved spec and plan: `pdd` output under
  `output/planning/` or a GitHub issue that states the steps and
  acceptance criteria.
- Development-process tooling MUST NOT be written without a GitHub issue
  that states the steps and acceptance criteria.

*Reason:* design mistakes cost less to fix in a plan than in code.

**III. Evidence over claims.**
- An agent MUST NOT report work as done, fixed or passing without showing
  the command output that proves it.
- When no check exists or one was skipped, the report MUST say so.

*Reason:* a claim without output cannot be reviewed. This rule governs how
agents work on this repository. It is not an Ingenious product feature (see VII).

**IV. Humans own the gates.**
- Spec approval, design approval, merges and amendments to these principles
  MUST be decided by the maintainer. An agent MUST NOT approve or merge its
  own work.

*Reason:* accountability for what ships stays with a person.

**V. Open by default.**
- Ingenious's own code and docs MUST be licensed under Apache 2.0 (`LICENSE`,
  `NOTICE`).
- Third-party material MUST keep its own license file beside it and MUST be
  recorded in `NOTICE`. Material that only borrows an idea, with no copied
  text or code, needs neither.

*Reason:* anyone can reuse Ingenious, and every borrowed piece stays traceable.

**VI. Agent-agnostic tooling.**
- Project skills and workflows MUST live in `.agents/skills/` and MUST work
  for any coding agent that reads `AGENTS.md`.
- Tool-specific wiring MUST be limited to symlinks or config files (such as
  `.claude/skills/` and `CLAUDE.md`) that hold no rules of their own.

*Reason:* contributors can use whichever coding agent they prefer.

**VII. Ingenious speaks for itself.**
- Product docs (`docs/PRD.md`, `README.md` and any future product page)
  MUST describe Ingenious's own features and MUST NOT name competing products.
  Use "third-party CLI agents" for external agents.
- Product docs MUST NOT describe a verification gate, evidence reports or a
  "verification-first" positioning.
- Commits, PRs, issues, docs and code MUST NOT carry AI attribution: no
  `Co-Authored-By` trailers for an AI, no "Generated with" lines, no
  "Assisted by the code-assist SOP" footer, and no AI listed as author or
  owner. Status comments and issue/PR comments must follow the same rule.
  This holds even where an SOP or tool suggests otherwise.

*Reason:* the product is presented on its own terms, and the maintainer is
the author of record.

**VIII. Simplicity first.**
- A change MUST NOT add a language, service, datastore or runtime
  dependency beyond what `docs/PRD.md` names for its architecture,
  unless its plan records the simpler option considered and why it falls
  short. The named stacks are Rust (host, CLI and packages), Rust with
  Dioxus, vendored Rust/UI components and Tailwind CSS (the shared desktop
  and web UI), Kotlin with Jetpack Compose (Android), a browser-extension
  stack chosen in an ADR (Chrome extension) and Astro (marketing website),
  each only in its own surface.
- The shipped desktop and web apps MUST NOT contain React, TypeScript or
  other JavaScript application code. Node.js MAY be used only to build
  Tailwind CSS, for the non-Rust surfaces, and for optional JS/TS SDKs
  published for external developers. The React app in `apps/web/` stays
  only until the Dioxus UI replaces it (Epic #615).
- A new surface's framework (for example the Chrome extension's) MUST
  be chosen in an ADR under `docs/decisions/` before code for it lands.
- A change SHOULD NOT add code, config or docs that no current PRD
  requirement uses.

*Reason:* every extra part is one more thing to build, explain and keep
working.

### Governance

- Principles take precedence over every other section of this file and
  over any skill or SOP. Where they conflict, the principle wins until it
  is amended.
- An amendment goes in its own commit titled `[#N]: <change>` (or `docs(principles): <change>` if no issue exists).
  The commit body states the version bump and the reason.
- Versioning follows semver: MAJOR when a principle is removed or
  redefined, MINOR when one is added or materially expanded, PATCH for
  wording. Dates are ISO 8601.

**Version** 3.0.0 · **Ratified** 2026-10-30 · **Last amended** 2026-12-16

## Repository layout

- `apps/web/`: the React + TypeScript SPA (Vite, Tailwind CSS, Shadcn UI
  conventions, Biome for lint/format), being replaced by `apps/ui/`. Builds
  to `apps/web/dist`; pass that as `--static-dir` to serve it. `src/` is organized feature-first: each domain lives
  under `src/features/<domain>/` (currently `session`, `chat`, `stats`, `trajectory`, `workspace-panel`,
  `git`, `sandbox`, `terminal`), holding that domain's `components/`, `hooks/`, `api/`,
  `store/` (session's paged event store) and `model/` (chat's pure
  projection) as needed. Only genuinely cross-cutting code stays in the top-level
  shared layers: `components/ui/` (CLI-owned Shadcn primitives),
  `components/ai-elements/` (the hand-copied chat primitives —
  `message-scroller`, `message`, `bubble` — kept apart from `ui/` since
  they are not CLI-managed; see ADR
  [0002](docs/decisions/0002-shadcn-tailwind-web-ui.md) and
  [0010](docs/decisions/0010-full-shadcn-component-catalog.md)),
  `components/markdown/` (the shared Markdown renderer and code card; ADR
  [0013](docs/decisions/0013-render-markdown-with-react-markdown-and-shiki.md)),
  `hooks/` (`use-theme`, `use-mobile`), `lib/` (utils, router, platform,
  approval-modes, slash-commands, open-file, models, highlight), `i18n/` (the UI's string
  catalogue, `locales/en.json` and its translations, and the `t()` lookup every
  user-visible string goes through; `npm run check:i18n` fails on a key the catalogue
  lacks and reports keys nothing uses),
  `api/` (typed client, generated types), `pages/` (route-level composition) and `test/`
  (test helpers).
  Tests live in a sibling `__tests__/` folder next to the code they
  cover, mirroring its subfolders (for example
  `features/git/__tests__/components/GitBadge.test.tsx` tests
  `features/git/components/GitBadge.tsx`; `pages/__tests__/HomePage.test.tsx`
  tests `pages/HomePage.tsx`), rather than sitting beside the source file.
  See ADR [0009](docs/decisions/0009-feature-based-web-ui-structure.md).
- `apps/ui/`: the shared Pure-Rust UI (Dioxus 0.7, Tailwind CSS v4,
  `tw_merge`, Lucide icons) that builds as both the desktop app and the
  web app; a Cargo workspace whose `app/` crate `dx` builds for each
  target. `scripts/build-ui-web.sh` builds the web bundle into
  `apps/ui/dist`, which `ingenious-server` serves by default, and
  `./dev-start.sh` runs the host with `dx serve` for hot reload
  (`--desktop` for the desktop app). `scripts/build-ui-desktop.sh` builds
  the desktop app with the host beside it; the app starts that host with
  `--no-ui` when none answers. It replaces `apps/web/` feature by feature (Epic #615, ADR
  [0025](docs/decisions/0025-build-desktop-and-web-from-one-dioxus-ui-with-vendored-rust-ui.md)).
  Views look text up by key with `t`, `tf` and `tn` from `app/src/i18n.rs`
  and never write words in place; the test `app/tests/catalogue.rs`
  fails on a missing or unused key, on a translation whose placeholders
  differ from English, and on words written in a view (mark a literal
  that must stay, such as the product name, with
  `// i18n: not translatable`). `scripts/check-ui.sh` prints each
  language's coverage.
- `locales/`: the one catalogue of interface text every surface reads,
  `en.json` first, with English filling any missing key (ADR
  [0026](docs/decisions/0026-localize-every-surface-from-one-json-catalogue-with-english-fallback.md)).
  Views write numbers, money, dates and relative times with the app's
  `i18n::number`, `money`, `date`, `relative` and the rest, never with
  `format!`; a test in `apps/ui/app/tests/catalogue.rs` enforces it.
- `apps/android/`, `apps/extension/`, `apps/website/`: the Ingenious 2.0
  companion surfaces (PRD Part I §2), placeholders with a README until
  their epics land. `apps/desktop/` only points to `apps/ui`, which builds
  the desktop app. `packages/`: the launcher and the shared
  packages listed in `packages/README.md`. Each JavaScript folder is its
  own npm project with its own lockfile; there is no root workspace.
- `server/`: the Rust backend as a Cargo workspace — `ingenious-server` (the
  binary, wiring only) and
  `crates/{api-types,db,services,agent,git,utils,packages}` mapping to the
  PRD §8 module list. `agent` holds the model providers, tools, shell and
  sandbox; `git` holds the git integration; `services` holds projects,
  workspace, terminal and stats; `packages` reads and checks package
  manifests (PRD Part I §4; see ADR
  [0003](docs/decisions/0003-server-cargo-workspace.md)).
- `docs/PRD.md`: product requirements document — the source of truth for
  scope and features.
- `docs/reference/<project>/`: generated reference documentation for studied
  coding-agent projects, one markdown file per page.
- `docs/process/`: how Ingenious is built.
  - `project-board.md`: GitHub project board fields, views, workflows and
    `gh` commands.
  - `branch-protection.md`: `main` branch ruleset and how to reapply it;
    the ruleset JSON lives in `rulesets/`.
  - `agent-permissions.md`: what agents may do without asking, must ask
    about and must never do; each agent's implementation details.
  - `agent-adapters.md`: how to wire a new coding agent, the layer table,
    the add-an-agent checklist, and the completed Claude Code section.
  - `agent-hooks.md`: agent-agnostic hook specification and porting guide;
    the Claude Code implementation lives in `.claude/hooks/`.
  - `working-agreements.md`: how parallel agents claim work, avoid
    collisions, hand off and choose models.
  - `skill-ecosystem.md`: project skills by development area, and the
    external skill collections evaluated, adopted, deferred or rejected.
- `docs/agent-skills/`: how project skills are built and checked —
  `standards.md` (the Agent Skills specification,
  https://agentskills.io/specification, plus Ingenious's licensing, linking
  and registration rules, each marked error, warning or review),
  `authoring.md` (writing skills that trigger and help) and
  `validation.md` (running `check_skill.py`, every message and its fix).
- `.claude/settings.json`: the agent permission policy and pre-execution
  hooks implemented for Claude Code. Hook scripts live in `.claude/hooks/`;
  they reuse `.githooks/lib/checks.sh` and fail open. See
  [`docs/process/agent-hooks.md`](docs/process/agent-hooks.md) for the
  hook specification and porting guide. Personal overrides go in the
  Git-ignored `.claude/settings.local.json`.
- `.claude/rules/`: scoped rules files that Claude Code loads only when
  working in a matching path (`paths:` frontmatter). `frontend.md` for
  `apps/web/`, `server.md` for `server/`, `skills.md` for `.agents/skills/`
  and `.claude/`.
- `.claude/commands/`: project slash commands, one markdown file per command,
  invoked as `/<name>`. Currently: `/check`, `/build-web`, `/build-server`,
  `/fmt`.
- `.claude/agents/`: pre-defined subagent profiles, one markdown file per
  role. Currently: `reviewer` (independent code review with CRITICAL/WARNING/NOTE
  format) and `researcher` (evidence gathering with verified/plausible/unverified
  labelling).
- `docs/decisions/`: architecture decision records (`NNNN-kebab-title.md`)
  and their index in `README.md`. Managed with `decision-records`.
- `docs/ROADMAP.md`: milestone and epic breakdown kept in sync by
  `roadmap-planning`.
- `docs/retrospectives/`: retrospective documents produced by `retrospective`
  after epics or milestones close.
- `docs/feature-delivery.md`: the full feature delivery stage table —
  skills, outputs and human gates for every stage of feature work.
- `scripts/generate-docs.mjs`: writes `.docs-input/pages.json` into
  markdown pages under `docs/reference/`. The output folder is hard-coded in
  `OUTPUT_DIR`; update it before generating a new reference set.
- `.github/labels.json` and `scripts/sync-labels.mjs`: the GitHub label
  set as code and the script that syncs it (see "Issue tracking").
- `.github/ISSUE_TEMPLATE/`: issue forms for epics, stories, bugs and
  chores (see "Issue tracking").
- `.githooks/`: shared git hooks, their check library and AI attribution
  patterns; `scripts/setup-dev.sh` enables them and `scripts/test-hooks.sh`
  tests them (see "Development and validation").
- `.github/workflows/repo-hygiene.yml` and `scripts/check-*`: the CI
  repo-hygiene checks and the scripts they run; `scripts/check-all.sh`
  runs them locally (see "Continuous integration").
- `.github/prd-banned-names.txt`: competing product names that
  `docs/PRD.md` must not contain (Principle VII).
- `tools/clean-mark/`: local Node tool for converting web pages to clean
  markdown.
- `.docs-input/`: Git-ignored scratch input for `generate-docs.mjs`.
- `.worktrees/`: Git-ignored; holds worktrees created by hand or by
  `workspace-setup` (one sub-directory per slug).
- `.agents/skills/`: project skills shared by all agents.
  `.claude/skills/` holds symlinks to them for Claude Code.
  - `agent-sop/`: structured SOP workflows for change work and planning.
  - `adhd/`: parallel divergent ideation, vendored from
    https://github.com/UditAkhourii/adhd (MIT, see its `LICENSE`).
  - `skill-distill/`: distils a successful coding-agent session into a skill that lets an open-weight model reproduce the task, vendored from
    https://github.com/sybil-solutions/skill-distill (MIT, see its `LICENSE`).
  - `skill-creator/`: the standard way to add, adapt, vendor or check a
    project skill against the Agent Skills specification and
    `docs/agent-skills/standards.md`, adapted from https://github.com/obra/superpowers (MIT,
    see its `LICENSE`).
  - `find-skills/`: discovers installed project skills and suggests external
    skills that could be adapted; scans `.agents/skills/` frontmatter, searches
    upstream GitHub sources and routes skill creation to `skill-creator`; adapted
    from https://github.com/bytedance/deer-flow (MIT, see its `LICENSE`).
  - `web-design-guidelines/`: reviews `apps/web/src/` files against the live
    Vercel Web Interface Guidelines and Ingenious stack conventions (Tailwind,
    Shadcn UI, Biome, feature structure, ADRs 0002/0009/0010/0013); reports
    findings in `file:line` format; adapted from
    https://github.com/bytedance/deer-flow (MIT, see its `LICENSE`).
  - `skill-reviewer/`: audits an existing skill for readiness, trigger
    accuracy, workflow completeness and safety boundaries; runs `check_skill.py`
    for structural compliance then applies a semantic rubric in
    `references/review-rubric.md`; assigns `blocked`/`revise`/`ready` and an
    assurance level; adapted from https://github.com/bytedance/deer-flow (MIT,
    see its `LICENSE`).
  - `workspace-setup/`: gives change work an isolated, correctly named
    branch (or worktree) and records a baseline before the first edit,
    adapted from https://github.com/obra/superpowers (MIT, see its
    `LICENSE`).
  - `decision-records/`: write, supersede and index architecture decision
    records in `docs/decisions/`, adapted from
    https://github.com/addyosmani/agent-skills (MIT, see its `LICENSE`).
  - `roadmap-planning/`: turns `docs/PRD.md` into milestones, epics and
    stories on the GitHub project board, keeps `docs/ROADMAP.md` in sync
    and re-plans after PRD changes, adapted from
    https://github.com/addyosmani/agent-skills (MIT, see its `LICENSE`).
  - `plan-analysis/`: checks a feature's story, `pdd` design and plan,
    code tasks, ADRs and principles for gaps and conflicts before
    building, and lists the remaining work as new tasks after building,
    adapted from https://github.com/github/spec-kit (MIT, see its
    `LICENSE`).
  - `verify-before-done/`: no claim that work is done, fixed or passing
    without fresh command output, compared with the `workspace-setup`
    baseline and the acceptance criteria, adapted from
    https://github.com/obra/superpowers (MIT, see its `LICENSE`).
  - `change-review/`: two-sided review skill — request mode dispatches an
    independent reviewer subagent with a clean context; receive mode
    evaluates and responds to incoming feedback with technical rigor,
    adapted from https://github.com/obra/superpowers (MIT, see its
    `LICENSE`).
  - `address-pr-comments/`: fetches a PR's review threads and comments,
    triages each with `change-review` receive mode, lets the maintainer
    choose which to act on, fixes them, replies in-thread and resolves
    only the fixed ones, adapted from
    https://github.com/openai/skills (Apache-2.0) and
    https://github.com/mnapoli/skill-address-pr-review (MIT, see its
    `LICENSE`).
  - `branch-finishing/`: finishes a branch after verification and review —
    presents merge, PR or keep-as-is options, enforces commit conventions
    and AI attribution rules, links the issue and project board, and
    cleans up the workspace, adapted from
    https://github.com/obra/superpowers (MIT, see its `LICENSE`).
  - `branch-cleanup/`: lists remote branches whose PRs merged over 7 days
    ago (and stale ones to check), posts one proposal comment, and deletes
    only branches the maintainer names in chat; also prunes local branches
    whose upstream is gone. Run weekly by the `branch-cleanup` scheduled
    task, which only proposes.
  - `epic-health/`: reports on each In Progress epic — stories, matched
    PRs and CI, the `epic/<N>` branch and quiet stories — in one health
    comment per epic that it edits in place, and adds `stale` after 14
    quiet days. Not scheduled; invoke directly on request.
  - `retrospective/`: reviews a completed epic against its evidence
    (issues, PRs, review threads, ADRs, commits), produces a sourced
    retrospective document with an acceptance verdict, and proposes
    owned action items — especially improvements to `AGENTS.md`,
    principles, skills and agent memory, adapted from
    https://github.com/bmad-code-org/BMAD-METHOD (MIT, see its
    `LICENSE`).
  - `release-launch/`: prepares and runs an Ingenious npm release — readiness
    check, version derivation from conventional commits, Ingenious-specific
    pre-launch checklist (OS binaries, `npx` smoke test from the packed
    tarball, localhost-only binding, package contents, licences), staged
    rollout through npm dist-tags (`next` then `latest`), GitHub tag and
    release, post-launch verification, and a written rollback plan;
    every publish, dist-tag change or release creation needs explicit
    maintainer approval, adapted from
    https://github.com/addyosmani/agent-skills (MIT, see its `LICENSE`).
  - `auto-ship/`: builds a GitHub Epic or Story end-to-end. For an Epic,
    classifies stories as parallel/sequential/blocked, manages an
    `epic/<N>` branch, runs sessions in the right order and concurrency,
    validates each story PR, opens an epic PR, and reports a summary. For
    a Story, runs the full build pipeline (`workspace-setup` → `agent-sop`
    → `verify-before-done` → `change-review` → `branch-finishing`),
    enables GitHub auto-merge on the PR, and stewards CI and review until
    the branch lands.
  - `dependency-check/`: detects file-level conflicts between parallel
    in-progress branches before work starts or before a merge — computes
    changed-file sets per branch via `git diff --name-only`, reports
    overlapping files and conflicting branch pairs, flags hot files
    (`AGENTS.md`, `docs/PRD.md`, `apps/web/src/api/types.ts`,
    `.claude/settings.json`), recommends a landing order, and outputs a
    machine-readable JSON summary consumed by `auto-ship`.
  - `pr-heal/`: one integrated pipeline that fixes all open CI failures
    and addresses all open PR review comments on the current branch's
    pull request; uses a per-PR ledger for resumability, a triage-before-act
    classification gate, and an escalation siding for failures that cannot
    be auto-fixed.
  - `issue-create/`: single entry point for all agent-driven GitHub issue
    creation, ensuring consistent type, fields, sub-issue link and project
    board status.
  - `issue-triage/`: classifies and routes an incoming issue — infers Issue
    Type and area labels, sets the Priority project field, advances the
    board to Todo when complete, and posts a triage comment.
  - `signal-intake/`: classifies pasted external content (articles, posts,
    announcements, any signal relevant to Ingenious) into one of 13 categories,
    appends a structured entry to the matching per-category file under
    `docs/signal/` (e.g. `market-ecosystem-signal.md`, `agent-skill-opportunity.md`),
    and offers optional downstream actions (issue stub, ADR stub, skill
    pre-flight, process link) per category.
  - `create-branch/`: creates or resolves a Git branch for a GitHub issue
    using the issue's live type and number — owns issue-type discovery, slug
    normalization, branch-name generation, Git preflight checks, branch
    creation, checkout and verification.
  - `deep-research/`: structured, evidence-backed research on technologies, AI
    developments, products, architecture decisions, competitors and
    opportunities; auto-selects a research mode (quick, comparative, technical,
    deep, competitive, opportunity, AI technology), runs a phased
    investigate-validate-analyse workflow, and routes findings to
    `signal-intake`, `issue-create`, `decision-records`, `roadmap-planning` or
    `skill-creator` with a prepared handoff payload; adapted from
    https://github.com/bytedance/deer-flow (MIT, see its `LICENSE`).
  - `write-commit/`: stages and commits the current changes following the
    project's `[#N]: subject` commit format — extracts the issue number from
    the branch name, composes a subject line, shows it for confirmation,
    executes the commit, and verifies with `git log`.
  - `pr-creator/`: creates a GitHub pull request from the current branch —
    checks commit hygiene, pushes, builds a minimal body with `Closes #N`,
    runs the repo's PR body check, opens the PR, and adds it to the project
    board; no verify or review gates, so other skills can delegate to it.
  - `pr-gate/`: validates code changes locally before creating or updating a
    Pull Request — detects the tech stack and affected packages dynamically,
    aligns checks with the CI workflow, runs build/lint/type-check/format/tests
    in order, distinguishes new failures from pre-existing ones, fixes
    auto-fixable issues, and produces a structured `READY` / `BLOCKED` /
    `ESCALATION` report; invoked by `auto-ship` before raising or
    updating PRs; never commits, pushes or creates PRs itself.
  - `stack-recon/`: produces a structured, evidence-backed breakdown of
    every technology layer in a codebase or installed application — language,
    framework, build, testing, CI/CD, infra, observability, data and auth layers,
    each claim citing a specific file or dependency entry, with inline hedging for
    inferred or speculative claims; output follows the numbered-section table
    format in `references/output-format.md`.
  - `tdd/`: test-driven development reference — what a good test is, seam
    identification, anti-patterns and the red → green loop rules; vendored
    from https://github.com/mattpocock/skills (MIT, see its `LICENSE`).
  - `systematic-debugging/`: finds a bug's root cause before any fix — a
    red-capable feedback loop first, then minimise, ranked falsifiable
    hypotheses, tagged instrumentation, a regression test and a stop after
    three failed fixes; adapted from https://github.com/obra/superpowers
    and https://github.com/mattpocock/skills (MIT, see its `LICENSE`).
  - `simplicity-review/`: reviews a diff, PR or the whole repository only
    for what can be removed — dead code, single-use abstractions,
    hand-written standard library, and dependencies outside PRD §8 with no
    recorded reason (Principle VIII); one line per finding, applies
    nothing; adapted from https://github.com/StarQuant/ponytail-skill
    (MIT, see its `LICENSE`).
  - `frontend-design/`: designs and builds `apps/web` screens and
    components inside the `docs/design/` system — load the system, write a
    short design plan with every state, check it for default choices,
    build with tokens and Shadcn, then look at the rendered result before
    handing off to `web-design-guidelines`.
  - `grilling/`: interviews the maintainer in rounds of numbered questions
    with recommended answers until every decision a story, plan or design
    needs is settled, looking up facts itself; adapted from
    https://github.com/mattpocock/skills (MIT, see its `LICENSE`).
  - `handoff/`: compacts a paused session into a dated handoff document in
    `output/scratchpad/` and the working-agreements handoff comment, built
    from fresh `git` and check output; adapted from
    https://github.com/mattpocock/skills (MIT, see its `LICENSE`).
  - `humanizer/`: edits PR bodies, issues and docs to remove AI-writing
    patterns without losing facts, plus British spelling and Principle VII
    rules; adapted from https://github.com/blader/humanizer (MIT, see its
    `LICENSE`).
  - `diagram-design/`: Mermaid-first diagrams for the PRD, ADRs, designs
    and PRs, held to a node budget, one focal point and a caption; SVG only
    as an exception, on `docs/design/` tokens; adapted from
    https://github.com/cathrynlavery/diagram-design (MIT, see its
    `LICENSE`).
  - `webapp-testing/`: drives the running web UI with the Playwright
    already in `apps/web` — screenshots in light and dark at several
    widths, console and network errors, scripted flows; adapted from
    https://github.com/anthropics/skills (Apache-2.0, see its `LICENSE`).
  - `code-graph/`: builds an offline, code-only Graphify graph of the
    repository and answers structural questions with `query`, `path` and
    `explain`; install and `.gitignore` changes need the maintainer;
    adapted from https://github.com/Graphify-Labs/graphify (Apache-2.0,
    see its `LICENSE` and `NOTICE`).
  - `issue-autopilot/`: takes unattended work without a named issue —
    filters the open issues to an eligible pool, picks one at random
    (reproducible with a seed, previewable with `--dry-run`), then hands
    it through `workspace-setup`, `code-assist`, `pr-gate`,
    `change-review` and `branch-finishing` to one PR that waits for human
    review; never merges. Run every 3 hours by the `issue-autopilot`
    scheduled task.

  To add, adapt or vendor a skill, use `skill-creator`. It places the skill
  in `.agents/skills/<name>/`, links it with
  `ln -s ../../.agents/skills/<name> .claude/skills/<name>`, and records
  its licence in `NOTICE` and its purpose here.

## Front door

For any meaningful engineering request, start with front-door triage:

- **Epic automation**: Use `auto-ship` with an Epic issue number to
  orchestrate all stories end-to-end — it classifies stories as parallel
  or sequential, manages an `epic/<N>` branch, runs sessions concurrently
  or in order, validates each story PR, merges them into the epic branch,
  runs Epic-level checks, and opens an epic PR for the maintainer to merge
  into `main`. Use `auto-ship` with a Story issue number to build a single
  story. For scheduled pickup, pair with the `schedule` skill.
- **Unattended pickup**: Use `issue-autopilot` when asked to take on any
  eligible open issue without naming one. It selects one at random and
  stops at an open PR; `--dry-run` previews the pick.
- **Change work**: Use `workspace-setup` first to get a branch or worktree
  and a baseline (worktree creation needs maintainer consent). Then use
  `agent-sop` (`codebase-summary`, `pdd`, `code-task-generator`, or
  `code-assist`) for the build. After building, run `verify-before-done`,
  then `change-review`, then `branch-finishing`.
- **Roadmap**: Use `roadmap-planning` to decide what to build first or
  next, break the PRD or an epic into issues on the project board, replan
  after a PRD change, or report progress. It picks the feature; `pdd`
  designs it.
- **Product planning**: Use `roadmap-planning` first to break the area into
  epics and stories; then use the `pdd` workflow of `agent-sop` to turn a
  story into a design and implementation plan. Ground it in `docs/PRD.md`.
- **Sharpen a plan**: Use `grilling` to settle a story's or design's open
  decisions with the maintainer before `pdd`, `code-task-generator` or
  `decision-records`.
- **Ideation**: Use `adhd` for open-ended, high-stakes decisions such as
  architecture, naming, API surface, or fuzzy debugging, or when the user
  asks for `/adhd` or brainstorming. Its pre-flight gate decides whether a
  direct answer is better. Feed its shortlist into `pdd` when it leads to
  a feature.
- **Decisions**: Use `decision-records` when a significant technical
  choice is made, changed or needs justifying under Principle VIII. Its
  gate turns away choices that are cheap to reverse.
- **Plan check**: Use `plan-analysis` after `code-task-generator` and
  before `code-assist`, to check a feature's planning documents against
  each other and the principles; use its converge mode after building to
  list what is still missing.
- **Completion claims**: Use `verify-before-done` before saying work is
  done, fixed or passing, before committing, opening a PR or closing an
  issue, and before calling a failure pre-existing.
- **PR healing**: Use `pr-heal` when a PR has open CI failures, open review
  comments, or both and they all need fixing in one pass. It reads a per-PR
  ledger so interrupted runs resume cleanly, triages review comments before
  writing any code, and escalates failures it cannot auto-fix to a pinned
  siding comment so the pipeline never stalls. Use `address-pr-comments`
  instead when CI is already green and only review comments remain.
- **Debugging**: Use `systematic-debugging` for any bug, test or CI
  failure whose root cause is not yet known, before changing code.
- **UI work**: Use `frontend-design` to build or reshape an `apps/web`
  screen or component; `webapp-testing` shows it rendered;
  `web-design-guidelines` reviews the result.
- **Codebase questions**: Use `code-graph` for structural questions
  (callers, dependency paths, how parts connect) that one search will not
  answer.
- **Docs and diagrams**: Use `diagram-design` when a document or PR needs
  a diagram, and `humanizer` to edit prose for PR bodies, issues and docs
  before posting.
- **Pausing work**: Use `handoff` when stopping before a story is done.
- **Review work**: Use `change-review` for code reviews (request mode
  dispatches an independent reviewer; receive mode responds to feedback).
  Use `simplicity-review` to check a diff or the repository for
  over-engineering and Principle VIII.
  Use `plan-analysis` to review a feature's planning documents against
  each other and the principles. Use `address-pr-comments` to work through
  a PR's open review threads on GitHub: fetch, triage, fix (with maintainer
  approval) and reply in-thread. Human approval on the PR is the final gate
  (Principle IV).
- **Retrospective**: Use `retrospective` when an epic or milestone closes
  and the team wants to learn from it. It gathers evidence, analyses
  delivery, quality, spec alignment and process, gives an acceptance
  verdict and proposes action items. Nothing is applied without approval.
- **Release**: Use `release-launch` before any `npm publish`. It walks
  through the readiness check, version confirmation, the Ingenious-specific
  pre-launch checklist, staged npm rollout, GitHub tag and release,
  post-launch check and rollback plan. Every publish needs maintainer
  approval. Do not invoke it until the npm launcher and cross-platform
  binaries exist (PRD Phase 0).
- **Research**: Use `deep-research` for any investigation needing current
  evidence, source comparison or multi-dimension synthesis — technology
  evaluation, competitive analysis, architecture decisions, opportunity
  identification. It auto-selects a research mode, validates claims with
  labelled confidence levels, and routes findings to the appropriate skill
  for action with a prepared handoff payload.
- **Commit changes**: Use `write-commit` to stage and commit work following
  the project's `[#N]: subject` format. It extracts the issue number from
  the branch, auto-stages tracked files if nothing is staged, and verifies
  the commit. `code-assist` delegates its commit phase here automatically;
  invoke it directly for a standalone commit outside a full build flow.
- **Tech stack teardown**: Use `stack-recon` when asked to
  reverse-engineer or document the full technology stack of a codebase or
  installed application — phrases like "tech stack teardown", "what technologies
  does this use", "reverse-engineer the stack" or "full stack breakdown".
- **All other requests**: Use normal conversational or investigative behavior
  without forcing an SOP workflow.

If the request is ambiguous, ask one concise clarification.

## Feature delivery

Every feature follows a staged flow: product plan → explore → decide →
spec → tasks → check plan → workspace → build → verify → review →
integrate → release → learn. The full stage table with skills, outputs and
human gates is in [`docs/feature-delivery.md`](docs/feature-delivery.md).

**Entry points**

- **New product area**: `roadmap-planning` → `decision-records` → `pdd`.
- **Clear story**: `pdd` or `code-task-generator` (skip roadmap stages).
- **Small bug fix**: `workspace-setup` → build → verify → review → integrate.
- **Docs-only**: `workspace-setup` → verify → review → integrate.

**Non-skippable**: `verify-before-done` before any completion claim;
`branch-finishing` for every change that reaches `main`.

## Development and validation

`apps/web` (Biome, TypeScript, Vite) and `server` (Cargo) have their own
build, lint and test commands, listed below alongside the git hook tests
and repo-hygiene checks. Do not claim a check ran unless its exact command
was run after the last edit.

Run `scripts/setup-dev.sh` once after cloning. It enables the shared git
hooks in `.githooks/` (`git config core.hooksPath .githooks`), which apply
to every committer, human or agent:

- `commit-msg` requires the title to be `[#N]: subject`, where N is the
  GitHub issue number. The subject must be ≤ 72 characters with no
  trailing period. Git's own `Merge`, `Revert`, `fixup!`, `squash!` and
  `amend!` titles pass. It rejects AI attribution (Principle VII); human
  `Co-Authored-By` lines pass.
- `pre-commit` blocks commits on `main` and `master`, staged secret files
  (`.env`, `*.pem`, `id_rsa` and similar) and files over 5 MB, and a new
  skill in `.agents/skills/` whose `.claude/skills/` symlink is not
  staged. The maintainer can commit on `main` with `INGENIOUS_ALLOW_MAIN=1`,
  but such a commit can reach GitHub only through a PR (see "Conventions").

The checks live in `.githooks/lib/checks.sh` and the attribution patterns
in `.githooks/ai-attribution-patterns.txt`, so CI can source the same
code. Change checks and patterns there only.

- `scripts/check-all.sh` — run every CI check locally (see "Continuous
  integration"). Run it before reporting work as done.
- `cd apps/web && npm run build` — type-check and build the web SPA.
- `cd apps/web && npx biome check .` — lint and format-check the web SPA
  (`npx biome check --write .` to apply fixes).
- `cd apps/web && npm test` — run the web SPA's unit tests (Vitest).
- `cd server && UPDATE_API_TYPES=1 cargo test -p api-types` — regenerate
  `apps/web/src/api/types.ts` after changing `api-types`.
- `scripts/check-server.sh`, `scripts/check-web.sh` and
  `scripts/check-ui.sh` — the `build` CI workflow's checks, runnable
  locally (`scripts/check-ui.sh --build` also runs `dx build` for web and
  desktop; install the CLI with `cargo install dioxus-cli --version 0.7.9 --locked`;
  `--wasm` runs the transport contract against the browser socket).
- `scripts/check-rust.sh` — `cargo deny`, `cargo audit` and `typos`
  (install with `cargo install --locked cargo-deny cargo-audit typos-cli`;
  `cargo install --locked cargo-nextest` makes the other checks run tests
  under nextest).
- `cd server && cargo build --workspace` — build the Rust backend
  workspace.
- `cd server && cargo clippy --workspace --all-targets` — lint the Rust
  backend workspace.
- `cd server && cargo test --workspace` — run the Rust backend's tests.
- `scripts/test-hooks.sh` — test the git hooks against sample commit
  messages and commits in a throwaway repository.
- `node scripts/generate-docs.mjs` — regenerate a reference doc set from
  `.docs-input/pages.json`.
- `python3 .agents/skills/agent-sop/scripts/validate_sop.py <file.sop.md>` — validate the
  structure of a new or edited SOP.
- `node scripts/sync-labels.mjs` — compare GitHub labels with
  `.github/labels.json` (dry run). Add `--apply` to create and update
  labels, and `--prune` to list labels not in the file; deleting them
  needs `--apply --prune --yes` and the maintainer's approval.
- `python3 .agents/skills/skill-creator/scripts/check_skill.py [<name>]` —
  check a project skill against the Agent Skills specification (frontmatter
  fields, name, description and compatibility limits, size) and the
  Ingenious rules (relative links, symlink, licence, `NOTICE` entry,
  `AGENTS.md` registration); all skills when no name is given. Rules are in
  `docs/agent-skills/standards.md`; its tests run with
  `python3 -m pytest .agents/skills/skill-creator/scripts/tests`.

Agents follow the permission policy in
[`docs/process/agent-permissions.md`](docs/process/agent-permissions.md):
what they may do without asking, must ask about, and must never do, such
as `git commit --no-verify`, force-pushing or `npm publish`. An agent
without its own implementation of the policy follows it by hand.

Before claiming success, follow `verify-before-done`: read
`.agents/skills/verify-before-done/SKILL.md` before saying work is done,
fixed or passing, writing a status line, PR body or closing comment, or
saying a failure is pre-existing.

### Continuous integration

`.github/workflows/repo-hygiene.yml` runs on every pull request (opened,
synchronize, edited, reopened, labeled, unlabeled) and every push to
`main`. Local hooks can be skipped; CI cannot. Each job is a separate
status check with a stable name, and each runs one script, so
`scripts/check-all.sh` checks the same things locally (it skips
`pr-body`, which needs a pull request):

| Check | Script | Fails when |
| --- | --- | --- |
| `commits` | `scripts/check-commits.sh [<range>]` | a commit in the PR (or push) has a title that is neither `[#N]: subject` nor a conventional commit, or has AI attribution; names each SHA |
| `pr-body` | `scripts/check-pr-body.sh <title> <body-file> [<labels> [<head-branch>]]` | the PR title is not `[#N]: subject` or a conventional commit, the body has AI attribution, the body links no issue (`Closes`, `Fixes`, `Resolves` or `Refs #N`; a PR with the `chore` label needs none), a skills PR (title `feat(skills):`, `[#N]:`, or label `area:skills`) has no `Scenarios` heading, or the head branch breaks the branch convention |
| `skills` | `scripts/check-skills.sh` | a skill in `.agents/skills/` fails `skill-creator`'s `check_skill.py`: spec frontmatter, a broken relative link, `.claude/skills/` symlink, `LICENSE` and `NOTICE` for a `license:` field, or the bullet in this file |
| `sop` | `scripts/check-sop.sh` | a tracked `*.sop.md`, an `agent-sop/references/*.md` SOP or a change to `agent-sop/scripts/**` fails `validate_sop.py` |
| `notice` | `scripts/check-notice.sh` | a `docs/reference/<project>/` has no `LICENSE` or is not listed in `docs/reference/README.md` |
| `links` | `node scripts/check-links.mjs` | a relative link in `AGENTS.md`, `README.md`, `docs/**` (except `docs/reference/`) or `.agents/skills/**` points at a missing file |
| `prd-names` | `scripts/check-prd-names.sh` | `docs/PRD.md` contains a name from `.github/prd-banned-names.txt` |
| `names` | `scripts/check-names.sh` | a tracked file contains the old product name (word-boundary, case-insensitive) outside the allowlisted paths |

`.github/workflows/build.yml` runs `scripts/check-server.sh` (job
`server`: `cargo fmt --check`, clippy with warnings denied, tests; the
`api-types` tests fail when `apps/web/src/api/types.ts` drifts from the
Rust types), `scripts/check-web.sh` (job `web`: biome, Vitest, type
check and build) and `scripts/check-ui.sh` (job `ui`: fmt, clippy for the
desktop and WebAssembly builds, tests for `apps/ui`, the transport
contract on both sockets, and a check that no view names a transport or
a target's capabilities), plus `scripts/check-rust.sh` (job
`rust-quality`, on every change: `cargo deny` with `deny.toml` and
`cargo audit` for both Rust workspaces, and `typos` with `_typos.toml`)
on every pull request and push to `main`. Tests run under `cargo
nextest` where it is installed, with doc tests run separately.
`scripts/check-all.sh` also runs `scripts/check-ui.sh` and
`scripts/check-rust.sh` when `cargo` is installed; `check-rust.sh` skips
a tool that is not installed, and CI sets `INGENIOUS_REQUIRE_TOOLS=1` so
a missing tool fails there. An advisory is ignored only in both
`deny.toml` and the workspace's `.cargo/audit.toml`, with the reason in
a comment.

`validate_sop.py` rejects any file not named `*.sop.md`, but the agent-sop
references follow the same structure, so `check-sop.sh` validates each
one as a temporary `*.sop.md` copy. The workflow pins third-party actions
to a full commit SHA and grants only `contents: read` (plus
`pull-requests: read` for `pr-body`). Put new check logic in `scripts/`,
not in the workflow file.

## Issue tracking

See [`docs/process/issue-standards.md`](docs/process/issue-standards.md) for the complete issue creation and management standards.

Labels are defined in [`.github/labels.json`](.github/labels.json); each
description says when to apply the label. Use only these labels, and add
new ones to the file first, then sync.

Issue types are defined in [`.github/issue-types.json`](.github/issue-types.json).
Valid types: `Epic`, `Story`, `Bug`, `Task`.

- **Type**, exactly one: `epic`, `story`, `bug`, `task` (as GitHub Issue Types, not labels).
- **Area**, one or more: `area:agent`, `area:web-ui`, `area:board`,
  `area:server`, `area:launcher`, `area:skills`, `area:process`,
  `area:docs` (from `.github/labels.json`).

- **Flags**: `blocked`, `stale`, `needs-decision`, `good first issue`,
  `help wanted`.

Issues are filed through the forms in
[`.github/ISSUE_TEMPLATE/`](.github/ISSUE_TEMPLATE/): Epic, Story, Bug
and Task. Each form sets the GitHub Issue Type; triage applies area
labels and the milestone. Blank issues are disabled.

Agents creating issues via `gh` must use the same headings as
`.github/ISSUE_TEMPLATE/*.yml`: each field's `label` becomes a
`### <label>` heading, in the form's order, and the issue gets the
form's type label. Write the body to a file and pass `--body-file`.
For epics and stories, use the `roadmap-planning` templates, which
follow the forms.

Every issue and PR is tracked on the
[Ingenious project board](https://github.com/users/yokesh-ks/projects/34).
[`docs/process/project-board.md`](docs/process/project-board.md) holds
its fields, views, workflows, ids and the `gh` commands to update it.
Status moves in this order:

- **Backlog**: captured, not yet planned or refined; set when an item is
  added.
- **Todo**: refined and ready to start, dependencies met.
- **In Progress**: claimed; the agent assigns itself and sets this at
  `workspace-setup`.
- **In Review**: a PR is open and waits for review and the maintainer.
- **Done**: merged or closed.

## Working agreements

When several agents work on Ingenious at once, these rules prevent conflicts.
The full document is
[`docs/process/working-agreements.md`](docs/process/working-agreements.md).

- **Claim before you start:** only pick **Todo** issues with no open
  blockers. Assign, move to **In Progress** and post a claim comment.
- **One story per session**, one branch or worktree per story.
- **Check for overlapping files** before starting; if another In Progress
  issue touches the same files, pick different work or ask.
- **Shared hot files** (`AGENTS.md`, `NOTICE`, `docs/PRD.md`,
  `.claude/settings.json`): small, focused edits only; rebase often.
- **Handoff when pausing:** post a handoff comment (template in the doc)
  with state, branch, what's left, last verification and next step.
- **The builder does not review its own work.** `change-review` runs in a
  separate session for application code; for process, skill and docs
  PRs the automated reviewer plus the maintainer's review is enough.
- **Human gates stay human:** spec approval, ADR acceptance, PR merge,
  release and retro action items need the maintainer.
- **Ambiguous acceptance criteria:** stop, ask, label `needs-decision`.
- **Context hygiene:** context quality degrades around 40% and noticeably at 60%. Use subagents for tool-heavy work (search, build, test) to keep the main context clean. When context is high, prefer `/compact` with a focus hint over continuing in the same window. Prefer `/rewind` over trying to correct a failed attempt in-place. Heavy orchestration skills (`auto-ship`, `deep-research`, `change-review`, `code-graph`, `webapp-testing`) carry metadata `context: fork` — invoke them via the Agent tool with `subagent_type: "fork"` so their tool output stays out of the main context.

## Conventions

Licensing, product wording and attribution rules are in Principles V and
VII. Conventions here cover how those rules are applied:

- A vendored skill keeps its `LICENSE` inside its own folder under
  `.agents/skills/`.
- Each `docs/reference/<project>/` keeps the project's `LICENSE` and is
  listed in `docs/reference/README.md`.
- Branches are named `<type>/<issue-number>`, where `<type>`
  is one of `feat`, `fix`, `docs`, `chore`, `refactor`, `test`, `task` or `epic`,
  and `<issue-number>` is the GitHub issue number (for example `feat/42`,
  `task/335`). Branch from an up-to-date `origin/main`.
  Rename a harness-made branch before its first push (`workspace-setup`);
  CI's `pr-body` check rejects other names.
- Git worktrees made by hand go in `.worktrees/<slug>/` at the repository
  root, which is Git-ignored.
- `main` is protected by a repository ruleset: all changes land by
  squash-merged PR (rebase is also allowed) with every CI check green, and
  direct pushes, force pushes and deletion are blocked. Finish work by
  opening a PR, not by merging into `main` locally. Settings and how to
  reapply them are in
  [`docs/process/branch-protection.md`](docs/process/branch-protection.md).

## Agent SOP outputs

Treat `output/` as transient workflow material. It is Git-ignored and must
not contain source-controlled project documentation:

- `output/summary/` — repository summaries and generated documentation.
- `output/planning/{project_name}/` — PDD research, design, and plans.
- `output/tasks/{project_name}/` — generated code task files.
- `output/scratchpad/{project_name}/` — code-assist working notes.

## Custom Instructions
<!-- Human- or agent-maintained conventions. Preserved by codebase-summary. -->

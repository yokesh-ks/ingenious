---
name: stack-recon
description: Use when asked to reverse-engineer, analyse or document the full technology stack of a codebase or application — phrases like "tech stack teardown", "what technologies does this use", "reverse-engineer the stack", "identify all layers of the tooling", "full stack breakdown", or "what's this built with?" when the goal is a comprehensive, structured analysis rather than a single tool lookup or migration plan.
license: Apache-2.0
compatibility: Requires git, the GitHub CLI (gh), curl and jq.
---

# Stack Recon

Produces a structured, evidence-backed breakdown of every technology layer in a codebase or installed application. Every claim is tagged with its evidence source; inferences are leads, not conclusions, until a primary artefact is found.

## When not to use it

- **Single tool lookup** ("what does Vite do?") — answer directly.
- **Dependency audit** ("are packages outdated or vulnerable?") — use `dependency-check`.
- **Architecture review** ("is this design sound?") — use `plan-analysis` or `decision-records`.
- **Migration planning** ("help us move from X to Y") — this skill describes current state only.
- **Security audit** ("is our auth layer secure?") — use `security-review`.

## Workflow

### 1. Route by target type

Before probing anything, identify what surface is available and pick the matching approach:

| Target type | Primary artefacts to open |
| --- | --- |
| Source repository (local) | Manifests, lock files, CI workflows, Dockerfiles, dotfiles |
| Public GitHub/GitLab repo | Fetch in this order: (1) root manifest + lock file, (2) workspace package manifests if monorepo, (3) CI workflow files, (4) targeted per-package dives |
| Installed app bundle | Detect OS first (`uname -s` on Unix; `$env:OS` on Windows), then search in order — see **step 1.2** for the full lookup table. Do not ask the user for the path. |
| Container image | `Dockerfile`, `docker-compose.yml`, entrypoint scripts |
| Deployed web app (no source) | HTML source, `<script src>` paths, response headers, `robots.txt`, `/.well-known/` |
| Web resources (supplementary) | Project homepage, README, official blog, package registry (npm, crates.io), GitHub Releases / CHANGELOG — use after file-based probing to fill gaps or confirm inferences |

Analysis is static only. Do not start the application, make authenticated requests to live endpoints, or run untrusted code.

### 1.2 Locate an installed app bundle (cross-OS)

When the target is an installed desktop application, detect the OS and search the standard install locations in order. Stop at the first match.

**macOS** (`uname -s` → `Darwin`)
1. `/Applications/<Name>.app/Contents/Resources/`
2. `~/Applications/<Name>.app/Contents/Resources/`
3. Fallback: `find /Applications ~/Applications -name "<Name>.app" -maxdepth 2`

**Linux** (`uname -s` → `Linux`)
1. `/opt/<name>/` or `/opt/<Name>/`
2. `/usr/lib/<name>/`
3. `/usr/share/<name>/`
4. `~/.local/share/<name>/`
5. Snap: `/snap/<name>/current/`
6. Flatpak: `~/.var/app/<reverse.domain.Name>/` or `/var/lib/flatpak/app/<reverse.domain.Name>/`
7. Fallback: `find /opt /usr/lib /usr/share ~/.local/share -name "<name>" -maxdepth 3 2>/dev/null`

**Windows** (`$env:OS` → `Windows_NT`)
1. `C:\Program Files\<Name>
esources\`
2. `C:\Program Files (x86)\<Name>
esources\`
3. `%LOCALAPPDATA%\Programs\<Name>
esources\`
4. `%APPDATA%\<Name>\`
5. Fallback: `Get-ChildItem "C:\Program Files", "C:\Program Files (x86)", "$env:LOCALAPPDATA\Programs" -Filter <Name> -Recurse -Depth 2`

Once located, read in this order: `app.asar` or unpacked `resources/app/`, `package.json` inside the bundle, platform manifest (`Info.plist` on macOS, registry entries on Windows), binary paths, and any `node_modules` present.

**Route without asking.** When the prompt names a known app or repo, pick the target type and begin — do not ask the user to confirm which codebase or surface to use. Only stop to ask when the target is genuinely ambiguous (no app name, no repo URL, no path given) or when the standard locations turn up nothing.

### 1.5 Detect monorepo layout (if applicable)

Before opening the coverage matrix, check whether the target is a monorepo. Signs: a `workspaces` field in `package.json`, a `turbo.json` or `nx.json` at root, a `packages/` or `apps/` directory, or a Cargo workspace `[workspace]` in `Cargo.toml`.

If it is a monorepo:
1. Map the package list first (directory listing of `packages/`, `apps/`, workspace globs).
2. Identify which package owns each layer — build tooling may differ per package, linting config may live at root, the desktop app and CLI may use different frameworks.
3. Note the owner package alongside the evidence tag: `[file: packages/desktop/package.json:5]` not just `[file: package.json:5]`.

A monorepo where you only read the root manifest will produce a Partial or Unknown result for most layers. Read the root first, then the packages that matter for the layer you are probing.

### 2. Open a coverage matrix

Before reading any file, write a coverage matrix to `output/planning/<project-name>/stack-recon.md`:

```markdown
| Layer | Status | Evidence tag |
| --- | --- | --- |
| Language(s) | Pending | — |
| Runtime | Pending | — |
| Framework | Pending | — |
| Build tooling | Pending | — |
| Package manager | Pending | — |
| Testing | Pending | — |
| Linting / formatting | Pending | — |
| CI/CD | Pending | — |
| Infrastructure / deployment | Pending | — |
| Observability | Pending | — |
| Data / storage | Pending | — |
| Auth | Pending | — |
| IDE / editor integrations | Pending | — |
| Native / platform | Pending | — |
```

This is the work queue. Update a row to `Confirmed`, `Partial`, or `Unknown` as each layer is resolved. Write to disk after every layer — context is not durable storage.

### 3. Probe each layer

For each `Pending` row, work down the evidence ladder in order and stop at the highest level that answers the question:

| Level | Source | Tag to use |
| --- | --- | --- |
| 1 | Lock file or manifest (exact version) | `[file: path:line]` |
| 2 | Dedicated config file (e.g. `biome.json`, `.eslintrc`) | `[file: path]` |
| 3 | Import / `use` / `require` in source | `[file: path:line]` |
| 4 | Script or command in `package.json#scripts`, `Makefile`, or CI step | `[file: path]` |
| 4.5 | Official docs, project website, blog post, npm/crates.io page, or GitHub Release note | `[doc: url]` |
| 5 | File naming or directory structure alone | `[inferred: reason]` |
| 6 | Reasonable assumption with no artefact | `[speculative: reason]` |

Tag every claim inline with its evidence. See [references/evidence-tagging.md](references/evidence-tagging.md) for syntax and examples.

**Web resources (level 4.5):** fetch the project homepage, README, official blog, or package registry page after file-based probing to confirm inferences or fill gaps a sparse repo leaves open. A `[doc: url]` claim is more reliable than a file-naming inference but less reliable than a lock file — it confirms intent, not the deployed artefact. Use it to upgrade an `[inferred]` claim, never to replace a `[file]` one.

An inference at level 5 or 6 is a **lead, not a conclusion.** State what would confirm it. If nothing at levels 1–4.5 exists for a layer, mark it `Unknown` — do not promote a speculative claim to fill the gap.

### 4. Close open questions

Before writing the final document, review the coverage matrix. For each row that is not `Confirmed`:

- **Partial**: note which part is confirmed and what remains unknown.
- **Unknown**: state explicitly that the layer could not be determined from available evidence.

Do not claim the recon is complete while any row is still `Pending`. Every layer must reach one of `Confirmed / Partial / Unknown`.

### 5. Write the teardown document

Replace the coverage matrix stub with the full teardown, following the format in [references/output-format.md](references/output-format.md):

- **Current Read** (write this first): 3–5 bolded bullets naming the dominant design-intent signals visible in the stack — not technology listings, but what the stack choices say about the product direction. This requires having probed all layers first; write it last in your head, first on the page.
- Numbered sections with decimal subsections (1., 1.1, 2.3 …)
- Tables: `Component | Version | Evidence`
- Evidence tags inline in the Evidence cell
- Architecture diagram as an ASCII code block
- Dated footer naming what was inspected

### 6. Deliver

The finished file is `output/planning/<project-name>/stack-recon.md`.

Tell the user the path, the layers that ended `Unknown`, and any inferences that need a primary artefact to confirm.

## Outputs

- `output/planning/<project-name>/stack-recon.md`: the structured teardown document.

## Red flags

- Claiming a technology is present without a tag — every row in the table needs one.
- Promoting a level-5 or level-6 inference to `Confirmed` — that is a hallucination.
- Skipping a layer rather than marking it `Unknown` — gaps belong in the document.
- Starting the application or calling live endpoints to gather facts — static analysis only.
- Calling the recon complete while any coverage row is still `Pending`.
- Stating a version as exact when it came from prose rather than a lock file — mark it approximate.

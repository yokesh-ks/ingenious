# Stack Recon — Output Format

Modelled on the structure used in
[kohoj/codex-app-teardown](https://github.com/kohoj/codex-app-teardown),
with evidence tagging inspired by
[morluto/rea](https://github.com/morluto/rea) and
[alextnetto/res](https://github.com/alextnetto/res).

---

## Document skeleton

```markdown
# <Project Name> — Stack Recon

> **Disclaimer:** Third-party analysis based on publicly accessible files
> (manifests, lock files, CI config, source). No proprietary source was
> accessed or decompiled. See evidence tags for the basis of each claim.

* * *

## Coverage summary

| Layer | Status | Evidence tag |
| --- | --- | --- |
| Language(s) | ✓ Confirmed | `[file: tsconfig.json]` |
| Runtime | ✓ Confirmed | `[file: .nvmrc]` |
| Framework | ✓ Confirmed | `[file: package-lock.json:14]` |
| Build tooling | ✓ Confirmed | `[file: vite.config.ts]` |
| Package manager | ✓ Confirmed | `[file: package-lock.json]` |
| Testing | ~ Partial | `[file: vitest.config.ts]` — coverage tool unknown |
| Linting / formatting | ✓ Confirmed | `[file: biome.json]` |
| CI/CD | ✓ Confirmed | `[file: .github/workflows/ci.yml]` |
| Infrastructure | ~ Partial | `[file: Dockerfile]` — orchestration unknown |
| Observability | ✗ Unknown | No logging or tracing deps found |
| Data / storage | ✓ Confirmed | `[file: drizzle.config.ts]` |
| Auth | ✓ Confirmed | `[file: package-lock.json:388]` |
| IDE integrations | ~ Partial | `[inferred: .vscode/ present]` |
| Native / platform | ✗ Unknown | No Electron, Tauri or native-bridge deps found |

**Legend:** ✓ Confirmed · ~ Partial · ✗ Unknown

* * *

## Current Read

<3–5 bolded observations about the dominant design intent visible in the stack.
These are strategic reads, not technology listings.>

- **<Label>**: <one sentence>
- ...

* * *

## Overview

| Property | Value |
| --- | --- |
| Repository | `owner/repo` |
| Inspected revision | `<commit SHA or tag>` |
| Inspection date | YYYY-MM-DD |
| Primary language | <language> |
| Package manager | <package manager + lock file name> |
| Monorepo | Yes / No |

* * *

## 1. <Layer name>

<One sentence on what this layer covers.>

| Component | Version | Evidence |
| --- | --- | --- |
| <name> | <version or (speculative)> | `[file: path:line]` or `[inferred: reason]` |

### 1.1 <Sub-layer>

<Finer breakdown when a layer has multiple distinct parts.>

<Use an ASCII tree in a code block when showing module or file structure:>

```text
root/
  ├── apps/
  │   ├── web/      (React SPA)
  │   └── api/      (Node.js server)
  └── packages/
      └── ui/       (shared component library)
```

* * *

## <N>. Architecture Diagram

```text
┌─────────────────────────────────────────────────┐
│  <Top-level boundary>                            │
│  ┌────────────────┐   ┌────────────────────────┐ │
│  │  <Component A> │   │  <Component B>         │ │
│  └────────────────┘   └────────────────────────┘ │
└─────────────────────────────────────────────────┘
         │                        │
         ▼                        ▼
  <External dep>           <External dep>
```

* * *

## Key Design Highlights

1. **<Label>**: <one sentence on a notable design decision visible in the stack>
2. ...

* * *

## Open questions

<List any inferences that need a primary artefact to confirm, and any layers
that ended Unknown. Omit this section if every layer reached Confirmed.>

- **<Layer>**: `[inferred: ...]` — confirm by checking `<file or source>`.
- **<Layer>**: Unknown — no evidence found in available files.

* * *

_Inspected: <project> <version/SHA>, <date>._
```

---

## Column conventions

| Column | What to put |
| --- | --- |
| Component | The library, tool or service name. Use its canonical package name. |
| Version | Exact semver from lock file, or `~x.y` if range, or `(speculative)`, or `(runtime)`. |
| Evidence | A tag from [evidence-tagging.md](evidence-tagging.md): `[file: ...]`, `[inferred: ...]`, `[speculative: ...]`, or `[doc: ...]`. |

## Section ordering guidance

| Delivery surface | Suggested section order |
| --- | --- |
| Web SPA + API | Language → Runtime → Framework → Build → State/UI → Testing → CI/CD → Infra → Observability → Auth → Data |
| Desktop (Electron/Tauri) | Shell layer → Core engine → Frontend UI → Native modules → Protocols → Dev toolchain → Asset stats |
| CLI tool | Language → Core deps → Build → Testing → Distribution → CI/CD |
| Mobile (RN/Flutter) | Framework → Native bridge → UI components → State → Networking → Testing → CI/CD → Store tooling |

Always end with: Architecture Diagram → Key Design Highlights → Open questions (if any).

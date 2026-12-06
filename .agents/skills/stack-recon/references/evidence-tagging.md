# Evidence Tagging

Every technology claim in a stack-recon document carries a tag that records where the claim came from. The tag goes in the Evidence column of the teardown table.

---

## Tag syntax

| Tag | Meaning | Example |
| --- | --- | --- |
| `[file: path:line]` | Confirmed from a specific file line | `[file: package-lock.json:14]` |
| `[file: path]` | Confirmed from a file (line not applicable) | `[file: biome.json]` |
| `[inferred: reason]` | Derived from naming, structure, or pattern — not directly stated | `[inferred: chunk filenames in dist/ match Vite output pattern]` |
| `[speculative: reason]` | Reasonable assumption; no artefact found | `[speculative: common with Next.js projects; no config found]` |
| `[doc: url]` | Confirmed from public docs, project website, blog, npm/crates.io page, or changelog (evidence level 4.5 — confirms intent, not the deployed artefact) | `[doc: https://opencode.ai/blog/architecture]` |

---

## Rules

**A tag is not a hedge.** A `[file: ...]` tag means you read that file and the claim is there. Do not write `[file: ...]` for a file you have not read.

**An inference is a lead, not a conclusion.** A `[inferred: ...]` claim must state what artefact would confirm it. If nothing at levels 1–4 of the evidence ladder exists, mark the layer `Unknown` rather than filing a speculative inference as fact.

**A `[speculative: ...]` claim must be visually distinct.** Add `(speculative)` to the Version cell too:

```markdown
| Vercel | (speculative) | `[speculative: no vercel.json or .vercel/ found; inferred from package.json "deploy" script]` |
```

**Version precision follows the source.** If the version came from a lock file, it is exact. If it came from a `^` range in `package.json`, write the range. If it came from prose or a README, write `~x.y (approximate)`.

---

## Examples

### Confirmed from lock file

```markdown
| React | 18.3.1 | `[file: package-lock.json:142]` |
```

### Inferred from directory structure

```markdown
| Vite | (inferred) | `[inferred: dist/ contains vite-manifest.json and chunk filenames match Rollup output]` |
```

### Speculative — no artefact

```markdown
| Datadog | (speculative) | `[speculative: no dd-agent config found; "DD_API_KEY" appears in .env.example]` |
```

### Unknown layer

```markdown
| Observability | Not determined | No logging, tracing, or metrics deps found in package.json or Cargo.toml. |
```

---

## In the coverage matrix

The Evidence tag column in the coverage matrix holds the highest-confidence tag found for that layer, or `—` while still Pending:

```markdown
| Layer | Status | Evidence tag |
| --- | --- | --- |
| Framework | Confirmed | `[file: package-lock.json:14]` |
| Observability | Unknown | — |
| Infrastructure | Partial | `[file: Dockerfile]` — runtime confirmed; orchestration unknown |
```

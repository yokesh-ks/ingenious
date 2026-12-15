---
paths: ["apps/web/**"]
---

# Frontend rules

Stack: React + TypeScript, Vite, Tailwind CSS, Shadcn UI, Biome.

Feature-first structure: `src/features/<domain>/` for domain code (session, chat, stats, trajectory, workspace-panel, git, sandbox, terminal). Shared code goes in `components/ui/`, `components/ai-elements/`, `components/markdown/`, `hooks/`, `lib/`, `api/`, `pages/`. Tests in a sibling `__tests__/` folder mirroring the source structure.

Commands:
- Lint/format: `cd apps/web && npx biome check --write .`
- Build + type-check: `cd apps/web && npm run build`
- Tests: `cd apps/web && npm test`

<important if="you are about to change server/crates/api-types/ or any Rust type that maps to the TypeScript API">
After changing api-types, you MUST regenerate the TypeScript types or the build CI will fail:
`cd server && UPDATE_API_TYPES=1 cargo test -p api-types`
</important>

<important if="you are adding a new UI component">
Check ADR 0010 before creating a new component — it may already exist in the Shadcn catalog. Run `npx shadcn@latest add <name>` to add CLI-managed primitives; hand-copy ai-elements components (message-scroller, message, bubble) separately.
</important>

ADRs: 0002 (Shadcn/Tailwind), 0009 (feature structure), 0010 (Shadcn catalog), 0013 (Markdown renderer).

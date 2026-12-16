# Ingenious 2.0 — references and inspiration

This table maps the products, projects and protocols that informed
[PRD Part I](../PRD.md) to what each informed. It lives here, outside the
PRD, because product docs do not name other products (AGENTS.md
Principle VII). It is research input only: Ingenious copies no code or
text from these sources unless a folder under `docs/reference/` and
`NOTICE` say so.

| Reference | Used for | Link |
| :--- | :--- | :--- |
| Codex App Teardown | Two-layer architecture, local core engine, thread-first model, policy as a product surface, native control surface, observability (PRD §5) | https://github.com/kohoj/codex-app-teardown |
| Plane | Work tracking UI and behaviour, without intake and organization governance (PRD §8.1) | https://github.com/makeplane/plane |
| DeepSeek Harness | Work session features, harness features and popular plugins built natively, scheduler semantics (PRD §8.2, §10) | https://github.com/deepseek-ai/deepseek-harness |
| Jan | Local-first chat, OpenAI-compatible API, MCP (PRD §7) | https://github.com/janhq/jan |
| Vane-Community | Answering engine, search modes, SearXNG, sources, widgets, waypoints, scratchpad, AI presentations, model statistics, API playground, security (PRD §7) | https://github.com/akowynia/vane-community |
| Hermes Agent | Bot skills, plugins, connectors, tools, messaging gateway, memory and learning loop, subagents, backends (PRD §9) | https://github.com/NousResearch/hermes-agent |
| OpenBot | Bot roster, approvals, local-first harness, channels, rooms, voice (PRD §9) | https://github.com/CopilotKit/OpenBot |
| OpenMausBot | Bot roster, approvals, local-first harness, channels, rooms, voice (PRD §9) | https://github.com/milind-soni/OpenMausBot |
| Vibe Kanban | Session cards, worktree workflow, Kanban integration (PRD §8.1) | https://github.com/BloopAI/vibe-kanban |
| Devin Security Hub and Security Bot | Security Hub, findings and threats, red teaming, Security Bot, plan gating (PRD §13) | https://docs.devin.ai (product docs; no public repository) |
| OpenCode and its Chrome extension | Settings, pairing QR and link flow, WebFetch, Plan and Build modes, browser extension patterns (PRD §8.2, §8.5, §15, §16) | https://github.com/anomalyco/opencode |
| Claude Code Artifacts | Live self-contained pages, versioning, sharing, comments, MCP calls, the Artifacts screen (PRD §11) | https://code.claude.com/docs/en/artifacts (official docs) |
| Manus, Claude and ChatGPT browser use | Browser interaction, page context, browser agent actions (PRD §16) | Product references (no single public repository) |
| OpenUsage for Windows | Usage providers, tray gauge, priority board, trend charts, share card, privacy model (PRD §14) | https://github.com/anilkumara9/openusage-windows |
| assistant-ui Dot Matrix | 5×5 dot-matrix indicator, 20 states, accessibility, motion (PRD §19.2) | https://github.com/assistant-ui/assistant-ui |
| shadcn/ui AI Elements | Pattern catalogue, Trace and Code Block, copy-in model (PRD §19.1) | https://github.com/vercel/ai-elements |
| Rust/UI | Component registry, Tailwind styling | https://github.com/rust-ui/ui |
| CopilotKit | Chat components, generative UI, shared state, human in the loop, frontend tools, Inspector, AG-UI stewardship (PRD §20) | https://github.com/CopilotKit/CopilotKit |
| AG-UI Protocol | Event-based agent and user interaction protocol (PRD §20) | https://github.com/ag-ui-protocol/ag-ui |
| A2UI | Open protocol for generative UI (PRD §20) | https://github.com/google/A2UI |
| assistant-ui | Composable chat primitives, headless mode, frontend tool calls, approvals (PRD §20) | https://github.com/assistant-ui/assistant-ui |
| Tambo | Generative UI SDK for React (PRD §20) | https://github.com/tambo-ai/tambo |
| Hashbrown | Browser-based agent framework (PRD §20) | https://github.com/liveloveapp/hashbrown |
| Vercel AI SDK | Tool approval patterns, generative UI from tool results, streaming UI hooks (PRD §20) | https://github.com/vercel/ai |
| MCP Apps | Sandboxed iframe UI resources attached to MCP tools (PRD §20) | https://github.com/modelcontextprotocol/ext-apps |
| WebMCP | App actions as WebMCP tools; voice agent integration (PRD §20) | https://github.com/webmachinelearning/webmcp |
| Astro | Marketing website framework (PRD §18) | https://github.com/withastro/astro |
| shadcn/ui | Design system reference for the website theme (PRD §18) | https://github.com/shadcn-ui/ui |

## Names the source PRD used that Part I describes generically

- **Usage providers (PRD §14):** Claude, ChatGPT (Codex), Cursor, Z.AI
  (GLM), GitHub Copilot, Antigravity, Grok, Devin, OpenRouter, Ollama,
  OpenCode, Muse, plus Ingenious-owned providers.
- **Bot CLI engines (PRD §9):** `claude`, `codex`, `grok`, or a custom
  binary.
- **First-run detection (PRD §21):** Claude, Codex and Ollama CLIs.
- **Connected apps (PRD §9):** a Composio-style integration layer.
- **Skills format (PRD §4.2, §9):** `agentskills.io`.

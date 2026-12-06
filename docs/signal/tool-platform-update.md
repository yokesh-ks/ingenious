# Signal log — Tool / platform update

External signals classified as "Tool / platform update" that could inform Ingenious's direction, process or build.
Entries are added by `/signal-intake`; each is classified, summarised and
linked to a downstream action where relevant.

---

## 2026-12-06 — Hugging Face speech-to-speech: local OpenAI Realtime-compatible voice pipeline

**Source:** https://github.com/huggingface/speech-to-speech
**Category:** 6. Tool / platform update

### Summary

Hugging Face open-sourced `speech-to-speech`, a cascaded voice pipeline (VAD → STT → LLM → TTS) that exposes an OpenAI Realtime API-compatible WebSocket interface. The pipeline uses Silero VAD, Parakeet-TDT 0.6B v3 STT, Qwen3.5-4B LLM (or any OpenAI-compatible model), and Qwen3-TTS, all running locally with no API keys. It powers the conversation backend for thousands of Reachy Mini robots. The library is Apache 2.0 licensed (14k stars, 1.8k forks). A companion showcase repo provides quick-start guides and recipes. The Realtime engine serves WebSocket and WebRTC transports via FastAPI/uvicorn, with each session running a queue-backed pipeline unit containing VAD, STT, LLM, and TTS stages that can be swapped independently.

### Analysis

This signal directly relates to PRD §6.1 (provider adapters, integrations) — Ingenious plans to support multiple model providers via MCP tools and provider adapters. The speech-to-speech library provides a local, open-source voice provider that speaks the OpenAI Realtime protocol, which could be integrated as a voice/speech provider adapter in Ingenious's provider system. The Apache 2.0 license is compatible with Ingenious's Apache 2.0 license (Principle V). The cascade architecture (swappable stages) aligns with Ingenious's "Simplicity first" principle (Principle VIII) by allowing incremental upgrades. No existing Ingenious issue or skill addresses voice/speech provider integration.

### What this means for Ingenious

Evaluate integrating speech-to-speech as a local voice provider adapter in Ingenious's provider system (PRD §6.1, §11). This would enable voice-based coding sessions in the web UI without cloud dependencies. Draft a chore issue to add a `voice` provider adapter crate/module that wraps the speech-to-speech Realtime WebSocket interface.

---

## 2026-12-06 — Kora: open-source Kubernetes control plane for production coding agents

**Source:** https://runkora.io
**Category:** 6. Tool / platform update

### Summary

Kora (ClearRoute) is an Apache 2.0-licensed open-source control plane for running Claude Code, Codex, and OpenCode agents on Kubernetes in production. Key capabilities: verified identity per agent (delegated agents never get more access than the person who started them); tool, action, and repository-scoped permissions with MCP tool filtering per agent grant; per-tenant/role/agent/person budget enforcement with run-stopping when limits are reached; in-flight credential injection so agents never hold credentials; durable runs with history, steering, and per-run sandboxes cleaned up on completion. Stack: Kubernetes + Istio + SPIRE, Helm or Argo CD install. It is listed #12 on GitHub Trending at time of post, next to a Google project.

### Analysis

Ingenious's PRD §8 names a `sandbox` crate as a future module; PRD §7 covers the sandbox and security model for agent execution. Kora provides a production-grade reference for the identity, permissions, budget, credential injection, and sandbox lifecycle patterns that Ingenious's agent module will need. No existing Ingenious crate or skill addresses Kubernetes-native agent sandboxing or delegated identity. Kora's Apache 2.0 license is compatible with Ingenious's Apache 2.0 license (Principle V). The credential injection gateway pattern directly addresses PRD §7's requirement for sandboxed agent execution without storing secrets in the sandbox. The budget enforcement model maps to Ingenious's planned token tracking (PRD §6.1 P2 "Cost estimate and token counter").

### What this means for Ingenious

Log and track Kora's design as a reference implementation for Ingenious's sandbox crate (`server/crates/agent`) and sandbox security model (PRD §7). No issue yet — evaluate when the sandbox crate stub is ready to implement. The identity delegation and per-run sandbox lifecycle patterns are worth studying before designing Ingenious's own execution model.

---

## 2026-12-06 — Alibaba Open Code Review: CLI for AI code review with LLM-agent hybrid

**Source:** https://github.com/alibaba/open-code-review
**Category:** 6. Tool / platform update

### Summary

Open Code Review (Alibaba) is an Apache 2.0-licensed CLI that reads a Git diff and posts review comments on exact lines. It ran internally at Alibaba for two years, served tens of thousands of developers, and found millions of defects before public release. It uses a hybrid architecture: fixed code handles which files get reviewed, grouping, rule application, and comment placement; the agent handles judgment (reading full files, codebase search, context retrieval). Benchmarked on 200 real PRs from 50 open-source repos in 10 languages with 1,505 issues checked by 80+ senior engineers. Against a general-purpose agent on the same model: higher precision and F1, about 1/9 of the tokens, lower recall (deliberate trade for less noise). Supports OpenAI-compatible and Anthropic-compatible models. 54k stars.

### Analysis

Ingenious's `change-review` skill dispatches an independent reviewer subagent for code review. Open Code Review's hybrid fixed-code/agent architecture is a materially different approach: fixed orchestration for file selection and comment placement reduces token cost by ~9× while improving precision at the cost of recall. This trade-off is relevant to Ingenious's PRD §6.1 P1 "Code review command (/review)" feature. The Apache 2.0 license is compatible with Ingenious's Apache 2.0 license (Principle V). The 54k stars and two-year internal track record are strong evidence of production readiness. The benchmark methodology (200 PRs, 1,505 issues, 80+ reviewers) could inform Ingenious's own evaluation approach.

### What this means for Ingenious

Evaluate the fixed-code/agent hybrid architecture as a design pattern for Ingenious's planned `/review` command (PRD §6.1 P1). The 1/9 token cost reduction at equal or better precision is significant for Ingenious's cost tracking goals (PRD §6.1 P2). Log and reference when designing the code review feature.

---

## 2026-12-06 — CPUI: CPU-rendered native desktop GUI framework in Rust

**Source:** https://github.com/DEEIX-AI/cpui
**Category:** 6. Tool / platform update

### Summary

CPUI (DEEIX-AI) is a Rust library for building native desktop GUIs without GPU rendering — everything is rendered on the CPU. Key metrics: 27 MB RAM idle (800×600 window), 2 MB basic executable, window opens in under 100 ms, 40+ built-in widgets, handles 100,000-row lists, supports Windows, macOS, and Linux. License and star count not confirmed in the post.

### Analysis

Ingenious's server is written in Rust (`server/`), but the product delivers a web UI launched via `npx ingenious` — a desktop app is explicitly a non-goal (PRD §3: "A desktop application. Ingenious is web-only"). CPUI is therefore not relevant to Ingenious's product direction. It is included as a Rust ecosystem signal for reference, as Ingenious contributors working on adjacent Rust tooling may find it useful.

### What this means for Ingenious

No action required. Logged as a Rust ecosystem signal only — CPUI does not align with Ingenious's web-only delivery model (PRD §3 non-goal).

---

## 2026-12-06 — fast-anything: Python-to-Rust performance migration CLI (MIT)

**Source:** https://github.com/el4cteo/fast-anything
**Category:** 6. Tool / platform update

### Summary

fast-anything is an MIT-licensed CLI and Claude Code plugin (also available as an MCP server) that finds the slowest purely-computational functions in a Python application and rewrites them in Rust. It operates in four steps: (1) scan — profiles the app and ranks functions by time and portability; (2) port — records up to 500 real calls and hands the agent a one-function Rust task; (3) verify — replays every recorded call plus edge cases (NaN, empty inputs, non-ASCII); (4) enable/disable — swaps Rust in under the same Python name, removes it byte-for-byte. No Rust is switched on until every case matches. In the author's demo: a fuzzy dedupe of 700 names went from 4.91 s to 42 ms. Install: `npm i -g @el4cteo/fast-anything`. Supports Python, Node, TypeScript, Ruby, Java, Go, PHP, C, C++ and C#.

### Analysis

Ingenious's server is written in Rust (`server/`), but `scripts/` are `mjs`/`sh`, not Python. fast-anything is relevant in two ways: (1) if Ingenious ever develops Python tooling under `scripts/`, fast-anything could optimize hot paths; (2) the port-then-verify pattern (record real calls, replay as a test suite, switch on only when all cases match) is an engineering discipline worth noting for performance work in Ingenious's Rust server. The MIT license is compatible with Ingenious's Apache 2.0 license (Principle V). The Claude Code plugin interface is consistent with Ingenious's agent-skill architecture.

### What this means for Ingenious

Log as a Rust ecosystem and performance-engineering signal. No immediate action — Ingenious's current scripts are `mjs`/`sh`, not Python. Reference if Python tooling is added under `scripts/` or if the port-then-verify discipline is documented as a performance pattern for `server/` crates.

---

## 2026-12-06 — mobile-agent-testers: GitHub Actions matrix testing for mobile apps (MIT, 100k stars)

**Source:** https://github.com/mobile-agent-testers/mobile-agent-testers
**Category:** 6. Tool / platform update

### Summary

mobile-agent-testers is an MIT-licensed GitHub Actions library (100k stars) that creates one CI job per device setup (locale, text size, RTL/LTR) and has Claude Code use the app on a virtual phone, reporting issues with screenshots. In a 100k-star AirDrop alternative mobile app, 29 of 46 reported bugs appeared on only one device setup. Targets apps that break in rarely-tested configurations: an iPhone SE in Swedish at maximum text size, or Arabic right-to-left.

### Analysis

Ingenious ships a web UI (`apps/web/`), not a mobile app. mobile-agent-testers is therefore not directly applicable to Ingenious's product. It is included as a CI/agent-testing ecosystem signal — the per-configuration GitHub Actions job matrix pattern is a generalisation of Ingenious's existing CI workflow (`repo-hygiene.yml`, `build.yml`), where adding per-configuration jobs (browser/viewport combinations for the web SPA) is a possible future CI enhancement. The 100k-star uptake suggests strong ecosystem adoption of agent-driven visual testing.

### What this means for Ingenious

Log as a CI/testing ecosystem signal. No immediate action — Ingenious's web SPA uses Vitest unit tests and type checks; visual regression testing is not yet in scope. Reference if visual testing for the web SPA is added to the roadmap.

---

## 2026-12-06 — AWS Emulator Test Console: local AWS testing with live call monitor (Vigneshwaran Sivagnanam)

**Source:** https://github.com/vigneshwaran-sivagnanam/aws-emulator-test-console
**Category:** 6. Tool / platform update

### Summary

Vigneshwaran Sivagnanam built an AWS Emulator Test Console on top of AWS's recently released in-memory AWS Emulator (callable with the same SDK and CLI as real AWS). The console adds a live call monitor: every AWS call shows request parameters, response, status, latency and errors in real time. Supports two capture modes: SDK-level capture and wire-level logging proxy (which also records calls from CLI or external scripts). Works with DynamoDB, SQS, S3. No extra installation required beyond the console itself. MIT-licensed, open for issue contributions.

### Analysis

Ingenious's Rust server (`server/crates/db/`) will interact with a datastore (PRD §8). If Ingenious's production deployment uses AWS-hosted storage (S3, DynamoDB) in future phases, the AWS Emulator + Test Console would enable local integration testing of those interactions without an AWS account or bill. The live call monitor's SDK-capture-vs-proxy-capture dual mode is directly analogous to the port-then-verify discipline described in the fast-anything signal (tool-platform-update.md). The local-first, no-bill-required approach aligns with Ingenious's development philosophy (Principle VIII — simplicity first). The MIT licence is compatible with Ingenious's Apache 2.0 licence.

### What this means for Ingenious

Log as a testing ecosystem signal. No immediate action — Ingenious's current PRD does not specify AWS as a backend. Reference if AWS-hosted storage or cloud deployment is added to the roadmap and local integration testing of AWS SDK calls is needed.

---

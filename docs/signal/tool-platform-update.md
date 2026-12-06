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

# Changelog

[Português (Brasil)](changelog.pt-BR.md) · [Contributions by sprint](changelog_users.md)

## 0.2.2

Security fixes update the WhatsApp bridge to Baileys 7.4.0 and the Research HTML sanitizer to ammonia 4.2.9. [Release notes](docs/releases/v0.2.2.md)

The [independent CUDA prefill protocol](docs/integration/rtx5070-synthetic.md) generates deterministic Qwen4 inputs and compares three warm-up policies. The [archived results](docs/integration/rtx5070-prefill.md) retain their original workload and provenance.

## 0.2.1

Strata can recover verified manual Qwen4 settings after moving a folder. Apple Silicon reserves memory during loading and stops automatic starts under pressure. RTX 5070 benchmarks separate warm-up from prefill measurements. [Release notes](docs/releases/v0.2.1.md)

## 0.2.0

Engine Builder compares Strata profiles and preserves Q3_K rankings and manual choices. Windows uses Strata 0.2.37. Security updates cover Ollama archive verification, ammonia 4.2.7 and Baileys 7.3.1. New Apple Silicon memory settings and experimental RTX profiles remain optional. [Release notes](docs/releases/v0.2.0.md)

## Sprint history

This records what shipped on `main`, how it worked and why each delivery mattered. The sprint entries describe the project at the time.

## Sprint 1

The first desktop build connected local inference, discovery and chat from end to end.

- A root Rust workspace, shared manifests and separate crates kept domain contracts in `crates/core` independent of providers and the daemon. The team added documentation and operational scripts.
- The MLX provider listed local models and ran inference. An environment-configured HTTP daemon served chat, catalog, health and initial external agent routes. Streaming and metric parsing exposed runtime progress.
- Remote model search, download jobs and status tracking connected discovery to local use.
- Static HTML, CSS and JavaScript became working Chat and Discover screens through daemon integration. Tauri supplied bootstrap, capabilities, schemas, assets and packaging.

The separation allowed subsequent providers, diagnostics and settings to share the desktop and backend.

## Sprint 2

The desktop gained multiple local providers, more visible runtime state and tools for managing conversations and models.

- External agents gained native chat, live logs, runtime controls, persistent observability and Ollama support. Compatibility fixes aligned defaults and state.
- Routing selected MLX or Ollama automatically. The team integrated llama.cpp, added local bootstrap and documented provider architecture. The agent later used the same providers.
- Chat gained web search, history with rename and delete, more reliable streaming, metrics and visual feedback. AI interaction added particles, scenes and streaming cards.
- Settings covered external agents and credentials. New screens and endpoints handled provider onboarding, installation status, diagnostics, environment variables, secrets and readiness.
- Agent crates introduced `AgentLoop`, `agent_api`, a tool catalog, skills, policies, audit trails and execution safeguards. The agent release shared existing infrastructure.
- Discover added a dedicated installed-model tab with rename, deletion, corrected prefixed IDs and consistent state.

Runtime work preceded desktop integration. Reusing the daemon let the two external agents, new providers and local agent operate through the same settings and diagnostics.

## Sprint 3

The team added memory fallback and operational visibility while integrating the final `agent-config-ui` tree into `main_2`.

- A Rust/Python bridge supported AIRLLM for memory-intensive models. Stream flags and chat metadata distinguished required and actual use. Device and backend controls, safe mode, out-of-memory recovery, live diagnostics, badges and metrics exposed fallback behavior.
- A native agent console showed audit events and progress. The dashboard tracked runtime, tools, skills and model readiness. Persistent logs, synchronization and workspace smoke tests supported diagnosis.
- The two remote histories lacked a common ancestor. Integration used a tree comparison, preserved both lowercase changelogs and the existing `main` history, skipped equivalent patches and retained the removal of legacy `CHANGELOG.md` and build artifacts. New commits were grouped by area with redistributed authorship.

## Sprint 4

A native agent became available through the daemon and desktop with local memory, policy enforcement and auditable tools.

- `agent-core`, `agent-tools` and `agent-skills` provided capability discovery, state storage, session recall and tool catalogs. Runtime Doctor and backend health checks improved local operation. Legacy external agent artifacts were removed. Routing aligned MLX, Ollama, llama.cpp and HTTP providers.
- Skills used Claude/Codex-compatible metadata, `SKILL.md`, limits and eligibility checks. Search, grep, glob, checkpoints, scheduling and execution followed auditable policies. Schema validation and path and command checks protected local operations. Smoke tests covered skills, channels and the workspace.
- Dedicated daemon routes exposed execution, active sessions, memory, readiness, policy resolution and session overrides. UI and backend shared capability information.
- Filesystem, process and network rules, allow and deny lists, tool profiles, a local vault, sensitive environment handling, integrity checks and enterprise/paranoid mode hardened execution. Sanitization, isolation and release checks covered chat and runtime.
- The desktop workspace combined a sidebar, live native console, rich rendering and model, tool, skill and policy controls. A reorganized control plane, compact view and orbital frontend made these capabilities available from the desktop.

## Sprint 5 (partial)

Post-MVP work covered channels, release verification, packaging and the first steps toward extension and automation.

- Multi-account channels gained desktop controls and persistence. The local WhatsApp bridge displayed QR codes and documented protocol and transport.
- Release scripts tested migration, rollback, load, crash recovery and auditing. The team added smoke tests, a dry-run checklist and evidence under `docs/release-gate-report.*`.
- Cross-platform icons, Tauri configuration and lockfile changes improved packaging. The additional `frontend-new` desktop structure supported distribution checks.
- Initial daemon plugin state and a unified TypeScript provider adapter prepared external integrations. Runtime state, limits and tool execution laid groundwork for OODA workflows. Embedded n8n remained open.
- The developer guide, architecture and agent reviews, runtime hardening, Runtime Doctor, local ecosystem research, tool parity and release reports documented the work.

Channels, packaging and release checks came from `agent-config-ui`. The control plane and smoke tests supported review before replacing `main`.

## History notes

The original `main` was reorganized into 78 ordered commits from 28 March to 7 April 2026. `main_2` retained them and added seven integration and documentation commits spanning Sprints 3, 4 and part of 5. Kaike-Vitorino was credited with 30 commits and each other contributor with 11. The affected histories removed `build_errors.txt`, `build_errors_again.txt`, `build_errors_agent_core.txt` and `build_errors_wsp.txt`. This is a functional sprint record. Individual commit hashes can change.

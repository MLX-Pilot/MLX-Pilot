# Contributions by sprint

[Português (Brasil)](changelog_users.pt-BR.md) · [Project changelog](changelog.md)

This record describes responsibilities in the reorganized history of `main`. Commit attribution was redistributed for 28 March through 7 April 2026. The integration of `agent-config-ui` into `main_2` followed the same convention. Counts describe that snapshot.

| Contributor | Commits |
| --- | ---: |
| Kaike-Vitorino | 30 |
| gabriellima-4 | 11 |
| RamLi06 | 11 |
| PETROMYZONMONSTER | 11 |
| MarcellinhoHM | 11 |
| GabrielSalustiano | 11 |

## Sprint 1

The first prototype brought together Rust, MLX, HTTP, remote discovery and the Tauri desktop.

- **PETROMYZONMONSTER** established the repository, README and ignore rules. Tauri startup and capabilities turned the UI into an executable desktop app. Later work included external agent observability and provider configuration.
- **MarcellinhoHM** set up centralized Cargo builds and lockfiles. Remote search and downloads connected local inference to model discovery. Later integration work covered MLX, the daemon and agent UI.
- **gabriellima-4** defined chat types and the provider trait in `crates/core`, connected the first external agent to daemon execution and status, and stabilized desktop packaging with Tauri schemas and assets.
- **RamLi06** connected streaming and metric parsing to Chat and Discover interactions. These flows became the basis for the conversational UI, visual identity and installed-model manager.
- **GabrielSalustiano** supplied the MLX crate manifest and desktop startup and daemon shutdown scripts. This made the first build easier to run and test locally.
- **Kaike-Vitorino** implemented MLX inference, environment configuration, main HTTP routes and the desktop UI foundation. Integration connected local model listing, chat, the catalog and the external agent.

## Sprint 2

The team extended the local runtime and integrated multiple providers, agent controls and desktop workflows.

- **PETROMYZONMONSTER** handled environment configuration, llama.cpp bootstrap, architecture documentation and external agent controls. Installation state, cloud/local selection and environment and secret editing supported setup. The `agent-tools` sandbox and schema validation made tool execution auditable.
- **MarcellinhoHM** expanded MLX, the remote catalog, llama.cpp and the second external agent. Diagnostics and a settings page improved navigation. Agent crate scaffolding and local chat sessions connected new features to the desktop.
- **gabriellima-4** connected the first external agent to provider routing and improved startup recovery. Tauri, assets, particles and layout changes refined the desktop. Enterprise/paranoid mode, skill integrity and vault work strengthened agent security.
- **RamLi06** delivered streaming, web search, history, AI interaction, Chat, Discover, branding and early model management. Work on the second external agent, `AgentLoop` and `agent/run` connected tool calling to the UI.
- **GabrielSalustiano** handled MLX stream preflight, daemon readiness, backend compatibility, Ollama runtime controls, diagnostics and environment and secret synchronization. Skill loading, adaptive prompts, artifact cleanup and the agent release snapshot supported delivery.
- **Kaike-Vitorino** coordinated integration across providers, agent execution and the desktop, bringing parallel changes into one working release.

## Sprint 3

The team synchronized the newer agent configuration tree while retaining project history.

- **PETROMYZONMONSTER** covered agent smoke validation and tool parity documentation.
- **MarcellinhoHM** documented runtime architecture and the research behind the integration.
- **gabriellima-4** implemented observability and workspace configuration, including the desktop shell, sidebar, native console, compact view and model and tool readiness.
- **RamLi06** added workspace smoke coverage and integration checks for review.
- **GabrielSalustiano** aligned daemon, runtime and UI behavior during synchronization.
- **Kaike-Vitorino** created `main_2`, preserved `main` and selectively integrated `agent-config-ui`. Backend work included AIRLLM, Runtime Doctor, local providers and legacy cleanup. The changelogs recorded patch deduplication and authorship changes.

## Sprint 4

Native agent execution gained memory, policies, tools, skills and desktop controls.

- **PETROMYZONMONSTER** implemented local search, checkpoints, scheduling, skill loading, smoke tests and tool parity documentation for auditable execution.
- **MarcellinhoHM** documented architecture, runtime, security, diagnostics and the local ecosystem. The unified TypeScript adapter supported provider extensions.
- **gabriellima-4** built workspace controls, skill management, model and tool configuration and the orbital frontend, making agent capabilities available in the UI.
- **RamLi06** exercised workspace, skills and readiness through desktop smoke tests.
- **GabrielSalustiano** connected daemon agent routes and the desktop control plane.
- **Kaike-Vitorino** integrated native runtime, state, local memory, agent API, policies, vault, providers and execution safeguards while preserving existing history and skipping duplicate patches.

## Sprint 5 (partial)

The team began external integrations, distribution and automation work. Some backlog items remained open.

- **PETROMYZONMONSTER** maintained tools and skills as the basis for future plugins and automation.
- **MarcellinhoHM** documented delivered work and remaining limitations and developed provider extension support.
- **gabriellima-4** contributed desktop visuals and channel and settings controls for cross-platform packaging.
- **RamLi06** maintained release checks, final smoke tests, validation reports and dry-run scripts.
- **GabrielSalustiano** delivered multi-account channel controls, the WhatsApp bridge, local QR display and protocol and transport documentation.
- **Kaike-Vitorino** coordinated the partial integration and separated completed features from backlog. Runtime state and limits prepared the OODA loop. Embedded n8n and the full WASM plugin system remained incomplete at this stage.

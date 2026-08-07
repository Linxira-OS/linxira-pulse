# Linxira Pulse Project Plan

This file is the durable project context. Update it whenever a decision,
milestone, migration rule, or current next step changes. It exists so work can
resume correctly after context compression or a handoff.

## Product definition

Linxira Pulse has two product modes backed by the same runtime:

1. A system-level AI runtime and service that remains available independently
   of the graphical client.
2. An optional AI companion experience using Live3D or Live2D renderers.

The first supported operating systems are Windows and Linux. Text chat is the
first vertical feature. Realtime voice, tool agents, and the system desktop
assistant remain first-class goals, not separate products.

## Fixed decisions

- First-party license: standard `AGPL-3.0-only`, without non-commercial terms.
- Commercial use is allowed, but covered modifications cannot be distributed
  or operated for network users as a closed-source version.
- Rust is the authoritative control plane and system runtime.
- Python is a supervised extension host for AI libraries and Python-only tools.
- Flutter is the planned primary Windows/Linux client.
- Live3D is the initial renderer priority; Live2D is developed against the same
  renderer-neutral event protocol.
- Lumi is the intended first-party VRM companion. Its external source and
  ownership are recorded in `assets/companions/lumi/ASSET.md`; import is blocked
  until its embedded VRM permissions match the intended distribution.
- Local and remote providers are adapters. No model name is allowed to define
  application behavior by itself; declared capabilities drive routing and UI.
- Legacy repositories are migration references, not source trees to merge.

## Repository tracking policy

Tracked:

- Source code, manifests, lockfiles, migrations, tests, documentation and CI.
- Sanitized examples such as `.env.example`.
- Small first-party assets with documented provenance and redistribution rights.

Never tracked:

- API keys, cookies, tokens, personal settings or machine-specific endpoints.
- Databases, logs, process IDs, workspaces, generated research output or sessions.
- Build output, package caches, local models, media captures or temporary clones.
- Third-party assets without a recorded source, version and license.

Before adding a new artifact class, update `.gitignore`, `.gitattributes`, and
`THIRD_PARTY_NOTICES.md` as appropriate.

## Legacy migration sources

Reviewed source snapshots contain no Git history:

- CMYKE `main` at `ba3da1453987703b8bfb1157092359ff826a9cd7`.
- N-T-AI `main` at `6c5b3e1297656338ecd5ae2b503a1d919ed70873`.

Migration rules:

- Migrate behavior and small, reviewed units through an allowlist.
- Reimplement authentication, secure storage, process supervision and sandboxing.
- Do not import `build`, `.dart_tool`, `.opencode`, databases, logs, workspaces,
  local settings, old brand assets or embedded research repositories.
- Preserve compatible third-party notices. Do not relicense proprietary assets.

## Target architecture

```text
Flutter UI
    |
versioned local API / event stream
    |
Rust pulse-daemon ---- SQLite / secure credential adapters
    |       |       \
    |       |        renderer event bus -> Live3D / Live2D process
    |       +---------- supervised Python extension host
    +------------------ per-task sandbox worker -> tools / MCP / OpenCode
```

The daemon is the only authority for sessions, provider configuration, memory,
permissions and audit state. UI, Python and renderer processes are replaceable
clients of versioned protocols.

## Provider protocols

First batch:

- OpenAI-compatible chat APIs, including LM Studio.
- Anthropic Messages API.
- Google Gemini generate-content API.
- DashScope/Qwen native generation API.
- Ollama native API.

Model capabilities are explicit: text, streaming, vision, tool calling,
structured output, reasoning, embeddings, audio input, audio output and realtime.
Capabilities belong to discovered or configured models, not to a provider as a
whole, because one endpoint may expose models with different abilities.

## Milestones

### M0 - Foundation

- [x] Adopt the unmodified standard `AGPL-3.0-only` license text.
- [x] Establish project decisions and repository tracking rules.
- [x] Create Rust workspace and versioned protocol crate.
- [x] Create initial provider registry and daemon endpoints.
- [x] Generate the official Flutter application after the Flutter SDK is installed.
- [x] Add source provenance rules and CI secret scanning.

### M1 - Text chat vertical slice

- [x] Provider configuration and OS-backed credential storage.
- [x] OpenAI-compatible model discovery and streaming chat for credential-free local endpoints.
- [x] SQLite conversation/message schema with tested migrations.
- [x] Flutter conversation list, history loading, chat stream, cancellation and retry.
- [ ] Linux systemd and Windows service packaging prototypes.

### M2 - Native provider coverage and character protocol

- [ ] Anthropic, Gemini and DashScope adapters.
- [x] Ollama Native model discovery and streaming chat adapter.
- [ ] Renderer-neutral expression, gaze, motion and speech events.
- [ ] Live3D VRM 1.0/VRMA proof of concept.
- [ ] Live2D adapter migration after Cubism and asset license review.

### M3 - Python host, tools and sandbox

- [ ] Supervised Python extension protocol and lifecycle.
- [ ] Tool registry, approval policy, audit records and cancellation.
- [ ] Linux per-exec namespaces, Bubblewrap, seccomp, Landlock and cgroup limits.
- [ ] Windows restricted token, ACL, Job Object and network policy prototype.

### M4 - Realtime and system assistant

- [ ] Audio capture adapters, VAD, streaming transport and interruption.
- [ ] Realtime/Omni provider capabilities.
- [ ] Tray, global shortcut, wake word and desktop context integrations.
- [ ] Companion mode hardening and renderer crash isolation.

### M5 - Remote and team operation

- [ ] Authenticated remote access, users, teams and workspaces.
- [ ] Multi-tenant policy, encrypted backups and administrative audit tools.
- [ ] Stronger isolated runners for hostile or shared workloads.

## Current status

Updated: 2026-07-20

- Repository started from a clean initial commit.
- Rust `1.97.1` and Cargo are available on the Windows development machine.
- Rust development and verification will use the user-managed WSL distribution;
  Visual Studio Build Tools will not be a required local development dependency.
- Active Linux development target: WSL `arch-linux-current`, aligned with the
  project's Arch-based Linux direction.
- Flutter and Dart use a repository-local SDK under ignored `.tooling/`, managed
  by tracked bootstrap scripts instead of global installation or global `PATH`.
- Legacy snapshots are local review references only and remain outside this repo.

## Verification log

2026-07-18:

- `cargo fmt --all --check`: passed after formatting the initial workspace.
- `cargo check --workspace --all-targets`: blocked before project compilation
  because the Windows MSVC linker `link.exe` is not installed or discoverable.
- Clippy and tests remain pending behind the same linker prerequisite.
- `Cargo.lock` was generated and is intentionally tracked.

2026-07-19:

- Arch WSL base development packages, `git`, `rustup`, GCC and make were installed.
- Rust `1.97.1` with `rustfmt` and `clippy` was installed in Arch WSL.
- `cargo fmt --all --check`: passed in Arch WSL.
- `cargo check --workspace --all-targets`: passed in Arch WSL.
- `cargo clippy --workspace --all-targets --all-features -- -D warnings`: passed
  in Arch WSL.
- `cargo test --workspace --all-features`: passed in Arch WSL.
- Repository-local Flutter bootstrap scripts were added and pinned to Flutter
  commit `ee80f08bbf97172ec030b8751ceab557177a34a6`.
- `apps/pulse-ui` was generated from the pinned local Flutter SDK and the default
  counter app was replaced with a Pulse shell placeholder.
- `flutter analyze`: passed for `apps/pulse-ui`.
- `flutter test`: passed for `apps/pulse-ui`.
- SQLite provider configuration and conversation summary storage were added with
  tested schema initialization in `pulse-storage`.
- OpenAI-compatible SSE chunk parsing was added and covered by unit tests in
  `pulse-providers`.
- The daemon now proxies OpenAI-compatible model discovery and SSE chat for
  credential-free local endpoints such as LM Studio.
- Flutter now connects to daemon health, providers, configurations,
  conversations, message persistence and streaming chat APIs.
- `docs/LEGACY_FEATURE_MATRIX.md` records the migration treatment and phase for
  the major CMYKE and N-T-AI capabilities.
- CI now verifies Rust, Flutter and repository history with Gitleaks.
- A live Arch WSL smoke test returned daemon health and all six built-in Provider
  descriptors; the temporary daemon was then terminated and its port verified closed.
- Flutter can create an LM Studio configuration, discover local models, create a
  conversation, persist user/assistant messages and render streamed SSE deltas.
- Flutter now loads persisted messages when selecting a conversation, owns the
  active stream subscription for immediate cancellation, and can retry the last
  user message.
- Ollama Native `/api/tags` discovery and `/api/chat` NDJSON streaming are
  translated by the daemon into the same model and SSE contracts used by the UI.
- Flutter offers tracked one-click local endpoint setup for both LM Studio and
  Ollama without storing credentials.
- `pulse-credentials` provides a testable credential boundary backed by Windows
  Credential Manager and Linux Secret Service. SQLite stores only opaque
  references, and daemon tests verify secrets remain outside the database.
- Lumi model metadata identifies VRoid Studio 2.4.1 as its generator. Ownership,
  SHA-256 and the current embedded-license mismatch are recorded under
  `assets/companions/lumi/ASSET.md`; the binary remains outside the repository.
- Local model import accepts GGUF, ONNX and SafeTensors. Absolute paths are sent
  once over the local API, stored only in the OS credential store, and excluded
  from SQLite records, API responses, UI labels, logs and tests.
- Four-level memory now has schema v4, filtered CRUD APIs and a visible Flutter
  workspace for L1 session summaries, L2 core memory, L3 journal and L4 knowledge.
- Memory APIs now support bounded title/content substring search, optional level
  filtering and a Flutter search control.
- `RendererEvent` now defines shared speech, emotion, gaze, motion, expression
  and visibility events for both Live3D and Live2D adapters.
- The daemon validates renderer event intensity and gaze ranges at
  `/api/v1/renderer/events`.
- `pulse-renderer` now provides a renderer-process boundary with a JSON-lines
  event loop and renderer-neutral snapshot state. VRM parsing and window output
  remain the next implementation layer.
- `pulse-renderer` now validates GLB containers and extracts VRM 1.0 name,
  authorship, generator and license metadata without accepting or returning a
  machine path in its public inspection API.
- SQLite schema v5 and `/api/v1/companions` persist VRM metadata while storing
  the actual model location only behind an OS credential reference.
- Flutter Companion can import `.vrm` files and display VRM version, authorship,
  generator and redistribution restrictions without displaying absolute paths.
- The renderer now builds a validated scene manifest for nodes, mesh primitives,
  accessors, materials, textures, VRM humanoid bones and preset/custom morph
  expressions. Invalid cross-array references are rejected before a GPU backend
  can consume them.
- A read-only smoke test parsed the external Lumi VRM as 194 nodes, 3 meshes,
  17 materials, 29 textures, 54 humanoid bones and 14 expressions. The model
  remains outside the repository and its restrictive embedded license is unchanged.
- GLB binary chunks now produce validated GPU upload plans for interleaved or
  packed accessors and embedded PNG/JPEG images. External resources, sparse
  accessors, invalid strides and out-of-range byte spans are rejected.
- The optional `graphics` feature adds a native `winit`/`wgpu` surface and a
  shared WGSL render pipeline. `--window` draws continuously with resize and
  surface-loss recovery; `--offscreen-check` renders and reads pixels without a
  window. The daemon disables this feature and does not carry graphics dependencies.
- An Arch WSL software-GPU smoke test rendered a 256x256 frame and found 14,016
  colored pixels, verifying a nonblank shader/pipeline/readback path.
- `docs/CAPABILITY_ACCEPTANCE.md` makes the complete legacy capability set an
  explicit acceptance contract rather than an optional backlog.
- Project-source secret pattern scan passed with `.tooling` and generated output
  excluded. Matching Google keys observed inside the ignored Flutter SDK belong
  to upstream Flutter DevTools and are not repository content.

## Immediate next steps

1. Add remote Provider configuration and credential forms to Flutter.
2. Upload validated VRM vertex/index data and replace the diagnostic triangle with mesh draw calls.
3. Connect imported GGUF models to a supervised llama.cpp runner.
4. Add memory import/export and hybrid retrieval foundations.

## Update rule

At the end of each meaningful work session:

1. Mark completed checklist items.
2. Record architecture decisions that changed.
3. Replace the immediate next steps with the actual next actions.
4. Record blockers and verification commands.

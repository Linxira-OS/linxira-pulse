# Capability Acceptance Contract

Every reasonable first-party capability from CMYKE and N-T-AI is part of the
target product. A capability is not considered migrated merely because a route,
screen or placeholder exists.

## Definition of done

Each capability must satisfy all applicable gates:

1. Versioned protocol and explicit ownership boundary.
2. Durable storage or an explicit non-persistence policy.
3. Credential, permission, privacy and resource controls.
4. Usable Windows/Linux UI or documented headless operation.
5. Unit, integration and failure-path tests.
6. Third-party source and license records.
7. Migration/import strategy for legacy user data when relevant.

## Product capability ledger

| Capability | Current state | Acceptance target |
|---|---|---|
| Text chat | Active vertical slice | Provider selection, history, cancel, retry, edit, branch, regenerate, attachments |
| OpenAI-compatible | Local endpoints operational | Remote credentials, model capabilities, retries, limits and contract tests |
| Ollama Native | Model discovery and chat operational | Capability probing, keep-alive options and error guidance |
| Anthropic | Planned | Messages API, tool use, vision and streaming |
| Gemini | Planned | GenerateContent, tool use, multimodal parts and streaming |
| DashScope/Qwen | Planned | Native generation, multimodal and streaming |
| Local model import | Privacy-safe bookmark operational | Supervised llama.cpp/ONNX runners and lifecycle controls |
| Four-level memory | Manual CRUD operational | Extraction, summary, hybrid search, deduplication, merge, archive, import/export |
| Notes/whiteboard | Planned | Markdown notes, revisions, summaries, links and audited Excalidraw build |
| Deep research | Planned | Durable jobs, clarification, evidence graph, citations and exports |
| Speech | Planned | STT/TTS, device routing, buffering, VAD and explicit recording indicators |
| Realtime | Planned | Duplex audio, partial transcripts, interruption, reconnect and metrics |
| Live3D | In progress | VRM 1.0, VRMA, gaze, lip sync, expressions, desktop pet and crash isolation |
| Live2D | Planned | Licensed Cubism adapter using the same renderer protocol |
| Bilibili | Planned | Danmaku/SC/gift/guard events, reconnect, credentials and arbitration |
| Tools/OpenCode | Planned | Registry, approval, audit, history, cancel and isolated workers |
| MCP | Planned | Client/server lifecycle, capability declarations and sandbox policy |
| Python extensions | Planned | Supervised host, manifest, health, cancellation and least privilege |
| Desktop integration | Partial shell | Tray, shortcuts, service install, capture permissions and companion windows |
| Remote/team | Deferred | TLS identity, users, teams, workspaces, tenant isolation and audit |

The authoritative implementation order remains in `PROJECT_PLAN.md`; source
anchors and migration treatment remain in `LEGACY_FEATURE_MATRIX.md`.

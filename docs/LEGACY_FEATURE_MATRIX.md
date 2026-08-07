# Legacy Feature Migration Matrix

This matrix tracks how proven behavior from CMYKE and N-T-AI enters Linxira
Pulse. The owner confirmed ownership of both projects' first-party code. That
does not change the licenses of embedded third-party code, SDKs, fonts, models
or media.

Reviewed snapshots:

- CMYKE `ba3da1453987703b8bfb1157092359ff826a9cd7`
- N-T-AI `6c5b3e1297656338ecd5ae2b503a1d919ed70873`

| Domain | Proven legacy behavior | Pulse destination | Treatment | Phase |
|---|---|---|---|---|
| Text chat | Multi-session chat, streaming, cancellation, retry, attachments and source-aware messages | `pulse-protocol`, `pulse-storage`, `pulse-daemon`, `pulse-ui` | Review small models/parsers; rewrite orchestration and persistence | M1 |
| Providers | OpenAI-compatible and Ollama transports; LLM, vision, TTS, STT, Realtime and Omni configuration | `pulse-providers` | Review stream parsing; rewrite HTTP clients, routing, credentials and capability discovery | M1-M2 |
| Memory | CMYKE four-level memory; N-T-AI hybrid vector/keyword retrieval | future `pulse-memory` | Preserve semantics and export formats; rewrite scoped storage, indexing and tenant isolation | M2, M5 |
| Speech | Incremental TTS, STT, buffering, Windows audio bridge and device workflows | future `pulse-audio` | Review deterministic chunking; rewrite devices, permissions, transport and supervision | M2-M4 |
| Realtime | Event contracts, interruption policy and HTTP audio chunks; native sessions remained incomplete | future `pulse-realtime` | Keep event/state-machine lessons; implement WebSocket/WebRTC sessions from new contracts | M4 |
| Research | Clarification, planning, evidence, cancellation and Office/PDF output workflows | future `pulse-research` | Review pure planners/export models; rewrite durable jobs, evidence trust and sandboxed tools | M3-M4 |
| Notes | Markdown notes, summaries, categories and Excalidraw scenes | future `pulse-notes` | Rewrite revisions/indexing; rebuild third-party editor bundle from an audited upstream version | M3 |
| Live3D | VRM loading, VRMA motions, gaze, expression, lip sync, quality controls and desktop pet behavior | future `pulse-live3d` | Priority migration of event mapping and stability logic; isolate renderer process | M2 |
| Live2D | Cubism rendering, model control, VTS integration and floating windows | future `pulse-live2d` | Rebuild adapter after Cubism and model license review; never assume AGPL covers the SDK/assets | M3-M4 |
| Bilibili | Room resolution, WBI signing, heartbeat, reconnect, danmaku, SC, gift and guard events | future channel adapter | Review protocol fixtures/parsers; rewrite credential storage, lifecycle and rate policy | M3-M4 |
| Tools | OpenCode run/history/cancel and skill workflows; partial MCP ideas | future `pulse-tools`, `pulse-sandbox` | Keep request semantics and tests; rewrite auth, process supervision, permissions and isolation | M3 |
| Python | FastAPI plugins and Python-only AI/audio/research ecosystem | `pulse-python-host` | Define versioned RPC/manifest; daemon supervises every process and capability | M3 |
| Desktop | Tray, transparent windows, click-through pet mode, capture and Windows audio integration | future `pulse-platform` | Review UX state machines; rewrite native bridges and permission UX | M1-M4 |
| Remote/team | Thin-client and pairing concepts; deployment and peer experiments | future auth/workspace modules | Rewrite completely with TLS, scoped identity, tenant-aware storage and audit | M5 |

## Mandatory gates

1. Record source path, snapshot commit, owner, license and modifications for each
   migrated unit.
2. Reimplement credentials, authentication, database migrations, process
   supervision, sandboxing, remote access and tenant isolation.
3. Exclude legacy build output, databases, logs, workspaces, local settings,
   embedded study repositories and old branding.
4. Register every third-party dependency or asset in `THIRD_PARTY_NOTICES.md`
   before distribution.
5. Treat web content, skills, MCP servers, model packages and uploaded archives
   as untrusted input.

## Legacy source anchors

- CMYKE chat: `lib/core/services/chat_engine.dart`
- CMYKE providers: `lib/core/transports/openai_transport.dart`,
  `lib/core/transports/ollama_transport.dart`
- CMYKE memory: `lib/core/repositories/memory_repository.dart`
- CMYKE speech: `lib/core/services/speech_client.dart`,
  `lib/core/services/incremental_tts_controller.dart`
- CMYKE Live3D: `lib/features/common/live3d_preview.dart`,
  `assets/live3d/viewer.html`
- CMYKE Bilibili: `lib/core/services/bilibili_danmaku_service.dart`
- CMYKE tools: `backend-rust/src/main.rs`, `lib/core/services/tool_router.dart`
- N-T-AI chat: `backend/app/services/chat_service.py`,
  `flutter_application/lib/core/services/chat_history_service.dart`
- N-T-AI memory: `backend/app/services/memory_system_service.py`
- N-T-AI audio: `backend/app/services/audio_service.py`
- N-T-AI Live2D: `backend/app/static/live2d/app.js`
- N-T-AI research: `backend/app/agents/deep_research/`
- N-T-AI notes: `flutter_application/lib/core/services/note_service.dart`

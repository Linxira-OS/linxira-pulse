# Legacy Migration

## Sources

- CMYKE: Flutter client, Rust gateway prototype, provider transports, memory,
  Bilibili integration, OpenCode workflow and Live3D experiments.
- N-T-AI: Flutter/FastAPI product prototype, Live2D, notes, research, audio and
  plugin feature definitions.

## Reuse classes

Direct review candidates:

- protocol/data models with clear ownership;
- deterministic parsers and their tests;
- provider request/stream parsing behavior;
- renderer event semantics;
- Bilibili protocol parsing;
- migration/export formats.

Reimplement from requirements:

- authentication and authorization;
- credential storage;
- process supervision and cancellation;
- sandbox and tool policy;
- database migrations and concurrency control;
- provider orchestration and runtime ownership.

Excluded by default:

- generated output and local runtime data;
- embedded study/reference repositories;
- proprietary or unclear-license assets;
- obsolete branding and role-specific content;
- hard-coded provider prices, model lists and credentials.

Every migrated unit must have a source record, ownership decision, tests and a
review confirming that no local configuration or third-party asset is included.

# Linxira Pulse

Linxira Pulse is a system-level AI assistant and runtime. Rust provides the
authoritative runtime, Python hosts AI-specific extensions, and Flutter will
provide the primary Windows and Linux client.

The project is in its foundation phase. The durable implementation plan and
current status live in [PROJECT_PLAN.md](PROJECT_PLAN.md).

## Current components

- `apps/pulse-daemon`: local Rust control-plane service.
- `apps/pulse-ui`: reserved Flutter client location and bootstrap notes.
- `crates/pulse-protocol`: versioned API and event contracts.
- `crates/pulse-providers`: provider protocol and capability registry.

## Development

```bash
cargo fmt --all --check
cargo check --workspace --all-targets
cargo test --workspace
cargo run -p pulse-daemon
```

The daemon listens on `127.0.0.1:4891` by default. Override it with
`LINXIRA_PULSE_BIND`.

## License

Linxira Pulse first-party code is licensed under `AGPL-3.0-only`. Third-party
code and assets remain under their original licenses.

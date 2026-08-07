# Linxira Pulse UI

Flutter shell for the Linxira Pulse local client.

## Scope

The Rust daemon remains the authoritative runtime. This application is the
desktop UI shell and must not duplicate provider orchestration, memory, tool
policy or sandbox logic.

Current status:

- generated from the pinned repository-local Flutter SDK;
- currently targets Windows and Linux;
- ready to connect to `pulse-daemon` through versioned local APIs and event streams.

## Local commands

```bash
../../tools/flutter.sh pub get
../../tools/flutter.sh analyze
../../tools/flutter.sh test
```

# Architecture

## Process boundaries

`pulse-daemon` is the authoritative control plane. It owns sessions, provider
configuration, memory, permissions, audit state and child-process supervision.

The Flutter UI, Python extension host and character renderers are untrusted in
the architectural sense: each receives only the capabilities and data required
for its task through a versioned protocol.

## Core principles

- One authoritative runtime; no duplicated Flutter or Python "brain".
- Structured commands and events instead of prompt-formatted internal control.
- Explicit model capabilities instead of provider/model-name conditionals.
- Fail-closed authorization around tools and external execution.
- Per-task worker isolation; the long-running daemon does not execute model
  commands directly.
- Renderer failures cannot terminate or corrupt the runtime.

## Platform service model

Linux uses a hardened systemd service and dedicated unprivileged account.
Windows uses a Windows Service or supervised user service, with a separate UI
process. Service availability means restartable and supervised, not impossible
for the administrator or kernel to terminate.

## API direction

The initial local HTTP API is a development bootstrap. Before remote access,
the project must add authenticated pairing, scoped tokens, origin controls and
transport security. Streaming chat may use SSE initially; realtime duplex audio
and control events require WebSocket or an equivalent bidirectional transport.

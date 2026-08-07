# Security Policy

Linxira Pulse is pre-release software. Do not expose the development daemon to
untrusted networks.

## Current trust boundary

- The daemon binds to `127.0.0.1:4891` by default.
- Local HTTP is a development transport, not an authentication boundary against
  other processes running as the same user.
- Remote access, pairing and multi-user operation are not implemented.
- Provider keys must never be placed in repository files, SQLite or request logs.
  The daemon stores them in Windows Credential Manager or Linux Secret Service;
  SQLite retains only opaque references such as `provider-1`.
- Credential-free local endpoints such as LM Studio and Ollama can be configured
  today. Remote credential setup uses the local daemon credential endpoint.
- Imported local model paths are treated as secrets. The import request is never
  logged, the OS credential store remembers the location, and SQLite/UI responses
  retain only a display name, format and opaque reference.
- Tool execution, MCP, OpenCode and Python plugins are not yet enabled in the new
  runtime; they will require per-task isolation and explicit approval.

## Reporting

Report vulnerabilities privately to the Linxira OS maintainers. Do not include
live credentials, private conversation data or exploit output from third-party
systems in public issues.

## Repository hygiene

- `.tooling`, build output, databases, logs and local settings are ignored.
- CI scans repository history with Gitleaks.
- Third-party code and assets require provenance and license review before
  distribution.

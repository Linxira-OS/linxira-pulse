# Development

## Windows prerequisites

- Rust `1.97.1` through rustup.
- Git and PowerShell 7.
- WSL2 with the user-selected Linux distribution for Rust development checks.

Visual Studio Build Tools are not required for the normal development workflow.
Native Windows release builds will require a separately approved Windows linker
strategy before packaging begins.

## Linux prerequisites

- Rust `1.97.1` through rustup.
- A C toolchain and linker appropriate for the distribution.
- Flutter Linux desktop prerequisites for the UI phase.

The current preferred Linux development environment is WSL `arch-linux-current`.

## Repository-local Flutter

Flutter and its bundled Dart SDK live under ignored `.tooling/flutter`. Bootstrap
the pinned SDK without modifying the global `PATH`:

```powershell
./tools/bootstrap-flutter.ps1
./tools/flutter.ps1 --version
```

```bash
./tools/bootstrap-flutter.sh
./tools/flutter.sh --version
```

If GitHub is slow from the current network, set `FLUTTER_GIT_URL` to a mirror
before bootstrapping. Example:

```powershell
$env:FLUTTER_GIT_URL = "https://mirror.example/flutter.git"
./tools/bootstrap-flutter.ps1
```

```bash
export FLUTTER_GIT_URL="https://mirror.example/flutter.git"
./tools/bootstrap-flutter.sh
```

## Required checks

```bash
cargo fmt --all --check
cargo check --workspace --all-targets
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
```

Generated build output belongs in `target/` and must not be committed. The root
`Cargo.lock` is committed because the workspace produces applications and needs
reproducible dependency resolution.

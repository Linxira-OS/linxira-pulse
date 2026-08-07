#!/usr/bin/env bash
set -euo pipefail

repository_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
flutter="$repository_root/.tooling/flutter/bin/flutter"

if [[ ! -x "$flutter" ]]; then
    echo "Flutter is not bootstrapped. Run ./tools/bootstrap-flutter.sh first." >&2
    exit 1
fi

exec "$flutter" "$@"

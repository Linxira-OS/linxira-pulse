#!/usr/bin/env bash
set -euo pipefail

repository_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
tooling_root="$repository_root/.tooling"
flutter_root="$tooling_root/flutter"
flutter_commit="$(sed -n 's/.*"flutter_commit": "\([^"]*\)".*/\1/p' "$repository_root/tools/toolchain-versions.json")"
flutter_git_url="${FLUTTER_GIT_URL:-https://github.com/flutter/flutter.git}"

mkdir -p "$tooling_root"

if [[ ! -d "$flutter_root/.git" ]]; then
    git clone --filter=blob:none --no-checkout "$flutter_git_url" "$flutter_root"
fi

git -C "$flutter_root" fetch --depth 1 origin "$flutter_commit"
git -C "$flutter_root" checkout --detach "$flutter_commit"
"$flutter_root/bin/flutter" --version

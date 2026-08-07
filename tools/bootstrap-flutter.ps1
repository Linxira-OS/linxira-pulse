$ErrorActionPreference = "Stop"

$RepositoryRoot = Split-Path -Parent $PSScriptRoot
$ToolingRoot = Join-Path $RepositoryRoot ".tooling"
$FlutterRoot = Join-Path $ToolingRoot "flutter"
$Versions = Get-Content (Join-Path $PSScriptRoot "toolchain-versions.json") | ConvertFrom-Json
$FlutterGitUrl = if ($env:FLUTTER_GIT_URL) { $env:FLUTTER_GIT_URL } else { "https://github.com/flutter/flutter.git" }

if (-not (Test-Path -LiteralPath $ToolingRoot)) {
    New-Item -ItemType Directory -Path $ToolingRoot | Out-Null
}

if (-not (Test-Path -LiteralPath (Join-Path $FlutterRoot ".git"))) {
    git clone --filter=blob:none --no-checkout $FlutterGitUrl $FlutterRoot
}

git -C $FlutterRoot fetch --depth 1 origin $Versions.flutter_commit
git -C $FlutterRoot checkout --detach $Versions.flutter_commit

& (Join-Path $FlutterRoot "bin/flutter.bat") --version

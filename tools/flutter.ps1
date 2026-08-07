$ErrorActionPreference = "Stop"

$RepositoryRoot = Split-Path -Parent $PSScriptRoot
$Flutter = Join-Path $RepositoryRoot ".tooling/flutter/bin/flutter.bat"

if (-not (Test-Path -LiteralPath $Flutter)) {
    throw "Flutter is not bootstrapped. Run ./tools/bootstrap-flutter.ps1 first."
}

& $Flutter @args
exit $LASTEXITCODE

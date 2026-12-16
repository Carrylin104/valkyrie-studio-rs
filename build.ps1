[CmdletBinding()]
param(
    [switch] $Offline,
    [switch] $RunTests
)
$ErrorActionPreference = 'Stop'
$priorFlags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location -LiteralPath $PSScriptRoot
try {
    # Avoid including the developer's home directory in Rust diagnostic strings.
    if (!$env:RUSTFLAGS -and !$env:CARGO_ENCODED_RUSTFLAGS -and $env:USERPROFILE) {
        $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=/build/user"
    }
    $artifacts = Join-Path $PSScriptRoot 'target'
    $options = @('--locked', '--release', '--target-dir', $artifacts)
    if ($Offline) { $options += '--offline' }
    if ($RunTests) {
        & cargo test @options
        if ($LASTEXITCODE -ne 0) { throw 'Rust tests failed' }
    }
    & cargo build @options
    if ($LASTEXITCODE -ne 0) { throw 'Build failed' }
    if ($env:CARGO_BUILD_TARGET) { $artifacts = Join-Path $artifacts $env:CARGO_BUILD_TARGET }
    $exe = Join-Path $artifacts 'release\ValkyrieDualStudio.exe'
    $out = Join-Path $PSScriptRoot 'dist-v443'
    New-Item -Path $out -ItemType Directory -Force | Out-Null
    $samples = Join-Path $out 'examples'
    New-Item -Path $samples -ItemType Directory -Force | Out-Null
    Copy-Item -LiteralPath $exe -Destination $out -Force
    Copy-Item -LiteralPath 'libs\WebView2Loader.dll' -Destination $out -Force
    Get-ChildItem -LiteralPath 'release-files' -File | Copy-Item -Destination $out -Force
    Get-ChildItem -LiteralPath 'examples' -Filter '*.vds.json' -File | Copy-Item -Destination $samples -Force
    if ($RunTests) {
        & python -X utf8 -B tests\smoke.py (Join-Path $out 'ValkyrieDualStudio.exe')
        if ($LASTEXITCODE -ne 0) { throw 'Isolated smoke test failed' }
        & python -X utf8 -B tests\themes44.py (Join-Path $out 'ValkyrieDualStudio.exe')
        if ($LASTEXITCODE -ne 0) { throw 'Theme compatibility test failed' }
        & python -X utf8 -B tests\b360.py (Join-Path $out 'ValkyrieDualStudio.exe')
        if ($LASTEXITCODE -ne 0) { throw 'B360 gallery test failed' }
        & python -X utf8 -B tests\preview_perf.py (Join-Path $out 'ValkyrieDualStudio.exe')
        if ($LASTEXITCODE -ne 0) { throw 'Dual preview test failed' }
    }
    Write-Host "Ready: $out"
}
finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $priorFlags
    Pop-Location
}

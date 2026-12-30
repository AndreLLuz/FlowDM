# Complete local regression matrix used during FlowDM refactoring.
# The individual scripts remain available as independent entry points.
$ErrorActionPreference = 'Stop'
$project = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path

function Invoke-RegressionStep {
    param(
        [string]$Name,
        [string]$Command,
        [string[]]$Arguments
    )
    Write-Output "=== $Name ==="
    & $Command @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$Name failed (exit $LASTEXITCODE)"
    }
}

Push-Location $project
try {
    Invoke-RegressionStep 'Rust formatting' 'cargo' @('fmt', '--all', '--', '--check')
    Invoke-RegressionStep 'Rust tests' 'cargo' @('test', '--offline', '--locked', '--quiet')
    Invoke-RegressionStep 'Release build' 'cargo' @(
        'build', '--offline', '--locked', '--release',
        '--bin', 'fluxodm', '--bin', 'fluxodm-native-host',
        '--bin', 'fluxodm-fetch', '--bin', 'fluxodm-torrent-fixture'
    )

    $extensionTests = @(Get-ChildItem -LiteralPath 'tests' -Filter '*.test.cjs' -File |
        Sort-Object Name | ForEach-Object { $_.FullName })
    if ($extensionTests.Count -eq 0) {
        throw 'No extension test files found'
    }
    Invoke-RegressionStep 'Extension tests' 'node' (@('--test') + $extensionTests)
    Invoke-RegressionStep 'Browser capture rules' 'node' @('scripts/test-browser-capture-rules.cjs')
    Invoke-RegressionStep 'Browser download races' 'node' @('scripts/test-browser-download-races.cjs')
    Invoke-RegressionStep 'Release Firefox host' 'node' @('scripts/test-firefox-host.cjs')
    Invoke-RegressionStep 'Native host registration' 'powershell.exe' @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/test-browser-registration.ps1'
    )
    Invoke-RegressionStep 'Installer and browser helper' 'powershell.exe' @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/test-installer-store-v019.ps1'
    )
    Invoke-RegressionStep 'Locale catalogs' 'node' @('scripts/check-locales.cjs')
    Write-Output '=== Packaged browser integration ==='
    & (Join-Path $PSScriptRoot 'test-package-v022.ps1')
    Write-Output 'FLOWDM_REGRESSION=PASS'
} finally {
    Pop-Location
}

param([string]$PackageDirectory)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$target = (Resolve-Path (Join-Path $root 'target')).Path
$fixtureName = 'flowdm-v023-package-test-' + [Guid]::NewGuid().ToString('N')
$fixture = Join-Path $target $fixtureName
New-Item -ItemType Directory -Path $fixture | Out-Null
$passed = $false

try {
    if (-not $PackageDirectory) {
        # Exercise the real package entry point with the just-built release.
        $release = Join-Path $fixture 'build-target\release'
        New-Item -ItemType Directory -Path $release -Force | Out-Null
        $canonical = Join-Path $target 'release'
        Copy-Item -LiteralPath (Join-Path $canonical 'fluxodm.exe'), (Join-Path $canonical 'fluxodm-native-host.exe') -Destination $release
        Copy-Item -LiteralPath (Join-Path $root 'help') -Destination (Join-Path $release 'help') -Recurse
        & (Join-Path $PSScriptRoot 'package-v022.ps1') -SkipBuild -Offline -PortableOnly -TargetDirectory $fixtureName | Out-Null
        $PackageDirectory = Join-Path $fixture 'package'
    }
    $PackageDirectory = (Resolve-Path -LiteralPath $PackageDirectory).Path
    Add-Type -AssemblyName System.IO.Compression,System.IO.Compression.FileSystem
    $portableZip = Join-Path $PackageDirectory 'FlowDM-Portable-0.2.3-x64.zip'
    $portable = [IO.Compression.ZipFile]::OpenRead($portableZip)
    try {
        if (-not $portable.GetEntry('browser-extension/manifest.json') -or -not $portable.GetEntry('browser-extension-firefox/manifest.json')) {
            throw 'Portable package is missing a browser extension manifest'
        }
        $prefix = 'browser-extension-firefox/'
        $firefoxEntries = @($portable.Entries | Where-Object { $_.FullName.StartsWith($prefix, [StringComparison]::Ordinal) })
        foreach ($store in @('Chrome', 'Edge', 'Opera', 'Firefox')) {
            $storeZip = Join-Path $PackageDirectory "FlowDM-Extension-$store-0.2.3.zip"
            $archive = [IO.Compression.ZipFile]::OpenRead($storeZip)
            try {
                if (-not $archive.GetEntry('manifest.json') -or -not $archive.GetEntry('icons/icon128.png') -or
                    @($archive.Entries | Where-Object { $_.FullName.Contains('\') }).Count) {
                    throw "$store package has missing files or illegal ZIP paths"
                }
                if ($store -eq 'Firefox') {
                    if ($archive.Entries.Count -ne $firefoxEntries.Count) { throw 'Firefox store and portable file counts differ' }
                    foreach ($entry in $archive.Entries) {
                        $staged = $portable.GetEntry($prefix + $entry.FullName)
                        if (-not $staged) { throw "Firefox portable package missing $($entry.FullName)" }
                        $storeStream = $entry.Open()
                        $portableStream = $staged.Open()
                        try {
                            if ((Get-FileHash -InputStream $storeStream).Hash -ne (Get-FileHash -InputStream $portableStream).Hash) {
                                throw "Firefox portable content differs for $($entry.FullName)"
                            }
                        } finally { $storeStream.Dispose(); $portableStream.Dispose() }
                    }
                }
            } finally { $archive.Dispose() }
        }
    } finally { $portable.Dispose() }

    # Register the extracted real package against the in-memory Registry fixture.
    $extracted = Join-Path $fixture 'extracted'
    [IO.Compression.ZipFile]::ExtractToDirectory($portableZip, $extracted)
    $compiler = Join-Path $env:windir 'Microsoft.NET\Framework64\v4.0.30319\csc.exe'
    $testExe = Join-Path $fixture 'NativeHostRegistrationTests.exe'
    & $compiler /nologo /codepage:65001 /target:exe /reference:System.Web.Extensions.dll "/out:$testExe" (Join-Path $root 'packaging\NativeHostRegistration.cs') (Join-Path $root 'packaging\tests\NativeHostRegistrationTests.cs')
    if ($LASTEXITCODE -ne 0) { throw 'Packaged registration test compilation failed' }
    & $testExe --package-root $extracted
    if ($LASTEXITCODE -ne 0) { throw 'Packaged Firefox registration test failed' }
    Write-Output 'PASS: Firefox installer/portable stage, four store ZIP paths and extracted package registration.'
    $passed = $true
} finally {
    if ($passed) {
        $resolved = (Resolve-Path -LiteralPath $fixture).Path
        if ((Split-Path -Parent $resolved) -ne $target -or (Split-Path -Leaf $resolved) -ne $fixtureName -or
            (Get-Item -LiteralPath $resolved).Attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Unexpected package test directory; cleanup refused'
        }
        Remove-Item -LiteralPath $resolved -Recurse -Force
    } else {
        Write-Output "Package test fixture retained: $fixture"
    }
}

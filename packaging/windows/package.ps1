# Build both Windows x64 distributions from one locked release executable.
[CmdletBinding()]
param(
    [string]$InnoSetup = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$target = Join-Path $root 'target'
$stage = Join-Path $target 'package-stage'
$output = Join-Path $target 'dist'
$platform = 'x86_64-pc-windows-msvc'
$installer = (Resolve-Path -LiteralPath $InnoSetup).Path

Push-Location -LiteralPath $root
try {
    $metadata = cargo metadata --locked --no-deps --format-version 1
    if ($LASTEXITCODE -ne 0) { throw 'Could not read the locked Cargo workspace' }
    $version = ($metadata | ConvertFrom-Json).packages.Where({ $_.name -eq 'cullr-app' })[0].version

    cargo build --locked --release -p cullr-app --target $platform --target-dir $target
    if ($LASTEXITCODE -ne 0) { throw 'Cullr release build failed' }

    New-Item -ItemType Directory -Force -Path $stage, $output | Out-Null
    Copy-Item -LiteralPath (Join-Path $target "$platform\release\cullr.exe") -Destination $stage -Force
    Copy-Item -LiteralPath 'LICENSE-MIT', 'LICENSE-APACHE' -Destination $stage -Force
    $files = 'cullr.exe', 'LICENSE-MIT', 'LICENSE-APACHE' | ForEach-Object { Join-Path $stage $_ }
    $portable = Join-Path $output 'Cullr-Portable-x64.zip'
    Compress-Archive -LiteralPath $files -DestinationPath $portable -Force

    & $installer "/DCullrVersion=$version" "/DCullrStage=$stage" "/DCullrOutput=$output" (Join-Path $PSScriptRoot 'Cullr.iss')
    if ($LASTEXITCODE -ne 0) { throw 'Cullr installer build failed' }

    $setup = Join-Path $output 'Cullr-Setup-x64.exe'
    $checksums = foreach ($file in $portable, $setup) {
        $hash = Get-FileHash -Algorithm SHA256 -LiteralPath $file
        '{0}  {1}' -f $hash.Hash.ToLowerInvariant(), (Split-Path -Leaf $file)
    }
    Set-Content -LiteralPath (Join-Path $output 'SHA256SUMS.txt') -Value $checksums -Encoding ascii
    Get-Item -LiteralPath $portable, $setup, (Join-Path $output 'SHA256SUMS.txt')
} finally {
    Pop-Location
}

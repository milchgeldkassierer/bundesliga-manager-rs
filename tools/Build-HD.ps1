# Run in a Windows x64 Developer PowerShell with Rust MSVC.
param(
    [Parameter(Mandatory)][string]$SdlDll,
    [Parameter(Mandatory)][string]$Destination
)
$ErrorActionPreference = 'Stop'
$dll = (Resolve-Path -LiteralPath $SdlDll).Path
$out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
if (Test-Path -LiteralPath $out) { throw "Choose a new output directory: $out" }
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location (Split-Path $PSScriptRoot)
try {
    $lib = (Resolve-Path windows-x64).Path
    $env:CARGO_ENCODED_RUSTFLAGS = @('-L',$lib,'-Ctarget-feature=+crt-static') -join [char]31
    $target = 'x86_64-pc-windows-msvc'
    $meta = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw "Cargo metadata failed" }
    cargo build --locked --profile portable --target $target -p bmp --features windows-portable
    if ($LASTEXITCODE) { throw "Cargo build failed" }
    New-Item -ItemType Directory -Path $out | Out-Null
    Copy-Item -LiteralPath "$($meta.target_directory)\$target\portable\bmp.exe" -Destination $out
    Copy-Item -LiteralPath $dll -Destination "$out\SDL2.dll"
    Copy-Item -LiteralPath windows-x64/Start.txt,windows-x64/Lizenzen -Destination $out -Recurse
    foreach ($asset in Get-Content crates/bmp/hd-files.txt) {
        $path = Join-Path "$out/HD" $asset
        New-Item -ItemType Directory -Force -Path (Split-Path $path) | Out-Null
        Copy-Item -LiteralPath "HD/$asset" -Destination $path
    }
    # Optional and replaceable, independent of the checksummed HD catalogue.
    if (Test-Path -LiteralPath HD/Wappen.zip -PathType Leaf) {
        Copy-Item -LiteralPath HD/Wappen.zip -Destination "$out/HD/Wappen.zip"
        Copy-Item -LiteralPath docs/hd/crests/sources.json -Destination "$out/Lizenzen/CREST-SOURCES.json"
    }
    Copy-Item -LiteralPath docs/mod2026/photos/SOURCES.md -Destination "$out/Lizenzen/PHOTO-CREDITS.md"
    $size = (Get-ChildItem -LiteralPath $out -Recurse -File | Measure-Object Length -Sum).Sum
    "Package: $out  ($([Math]::Round($size/1MB,2)) MiB). Supply your own Mod 2026 data directory."
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
    Pop-Location
}

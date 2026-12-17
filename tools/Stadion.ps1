# Run in the same x64 Developer PowerShell as Build-HD.ps1.
param([string]$Game = "$PSScriptRoot/../out/BMP-HD", [string]$Output = "$PSScriptRoot/../Debug")
$ErrorActionPreference = 'Stop'
$gamePath = (Resolve-Path -LiteralPath $Game).Path
$out = (New-Item -ItemType Directory -Force -Path $Output).FullName
Push-Location (Split-Path $PSScriptRoot)
$tmp = Join-Path ([IO.Path]::GetTempPath()) ("bmp-stadium-" + [guid]::NewGuid())
$keys = 'BMP_DATA','BMP_STADIUM_PACK','BMP_EXPORT_FACILITIES','PATH','CARGO_ENCODED_RUSTFLAGS'
$original = @{}
foreach ($key in $keys) { $original[$key] = [Environment]::GetEnvironmentVariable($key) }
try {
    $env:BMP_DATA = (Resolve-Path "$gamePath/data").Path
    $env:PATH = "$gamePath;$env:PATH"
    $env:CARGO_ENCODED_RUSTFLAGS = @('-L',(Resolve-Path windows-x64).Path,'-Ctarget-feature=+crt-static') -join [char]31
    $env:BMP_EXPORT_FACILITIES = (New-Item -ItemType Directory -Path $tmp).FullName
    $env:BMP_STADIUM_PACK = "$tmp/stadium.pack"
    cargo test --locked --release --target x86_64-pc-windows-msvc -p bmp --features windows-portable --bin bmp -- stadium_preview_matrix facility_artwork --test-threads=1
    if ($LASTEXITCODE -or !(Test-Path "$tmp/Ausbau.png") -or !(Test-Path $env:BMP_STADIUM_PACK)) { throw "Stadionexport fehlgeschlagen" }
    $compiler = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
    & $compiler /nologo /target:winexe /codepage:65001 /optimize+ "/resource:$tmp/stadium.pack,stadium.pack" "/resource:$tmp/Ausbau.png,fixtures.png" "/out:$out/Stadion-Debug.exe" /reference:System.Drawing.dll /reference:System.Windows.Forms.dll tools\Stadion.cs
    if ($LASTEXITCODE) {throw "Stadion-Debug konnte nicht kompiliert werden"}
} finally {
    foreach ($key in $keys) { [Environment]::SetEnvironmentVariable($key,$original[$key]) }
    Pop-Location
    if ((Test-Path -LiteralPath $tmp) -and (Resolve-Path -LiteralPath $tmp).Path -eq [IO.Path]::GetFullPath($tmp) -and (Split-Path $tmp -Leaf) -match '^bmp-stadium-[a-f0-9-]{36}$') {
        Remove-Item -LiteralPath $tmp -Recurse -Force
    }
}

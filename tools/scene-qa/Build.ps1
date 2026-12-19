# In einer x64 Developer PowerShell für Visual Studio mit Rust MSVC
param([string]$Destination="$PSScriptRoot/../../out/Spielszenen",
      [Parameter(Mandatory)][string]$Game,
      [switch]$Test)
$ErrorActionPreference='Stop'
$repo=(Resolve-Path "$PSScriptRoot/../..").Path
$Game=(Resolve-Path -LiteralPath $Game).Path
foreach($part in 'SDL2.dll','data/PIC','data/TORE'){
 if(!(Test-Path -LiteralPath "$Game/$part")){throw "Fehlt im Spielordner: $part"}
}
$Destination=$ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destination)
$lib=Join-Path $repo 'windows-x64'
$old=$env:CARGO_ENCODED_RUSTFLAGS
Push-Location $PSScriptRoot
try {
 $env:CARGO_ENCODED_RUSTFLAGS=@('-L',$lib,'-Ctarget-feature=+crt-static') -join [char]31
 if($Test){
    cargo test --locked --release --target x86_64-pc-windows-msvc
    if($LASTEXITCODE){throw "Rust-Tests fehlgeschlagen"}
 }
 $meta=cargo metadata --locked --format-version 1 --no-deps|ConvertFrom-Json
 if($LASTEXITCODE){throw 'Cargo metadata'}
 cargo build --locked --release --target x86_64-pc-windows-msvc
 if($LASTEXITCODE){throw 'Build fehlgeschlagen'}
 $d=(New-Item -ItemType Directory -Force $Destination).FullName
 New-Item -ItemType Directory -Force "$d/Assets","$d/Screenshots"|Out-Null
 $exe="$d/Spielszenen-Debug.exe"
 Copy-Item "$($meta.target_directory)/x86_64-pc-windows-msvc/release/scene-qa.exe" $exe -Force
 Copy-Item "$PSScriptRoot/Assets/Inconsolata.ttf" "$d/Assets" -Force
 Copy-Item "$Game/SDL2.dll" $d -Force
 Copy-Item "$lib/Lizenzen" $d -Recurse -Force
 Copy-Item "$PSScriptRoot/Anleitung.txt","$PSScriptRoot/interface.md" $d -Force
 Copy-Item "$PSScriptRoot/Assets/Inconsolata-OFL.txt" "$d/Lizenzen" -Force
 if(!(Test-Path "$d/Einstellungen.ini")){
    $data=(Resolve-Path -LiteralPath "$Game/data").Path
    [IO.File]::WriteAllText("$d/Einstellungen.ini","daten=$data"+[Environment]::NewLine)
 }
 if($Test){
    foreach($step in @('--check','--checkstadium','--checkfinal','--checktitle','--checkjubel','--testbuild','--smoke')){
        $p=Start-Process -FilePath $exe -ArgumentList "$step --data `"$Game/data`"" -Wait -WindowStyle Hidden -PassThru
        if($p.ExitCode){throw "Fehler bei $step. Siehe $d/Fehler.txt"}
    }
 }
 Write-Output $exe
} finally {
 $env:CARGO_ENCODED_RUSTFLAGS=$old
 Pop-Location
}
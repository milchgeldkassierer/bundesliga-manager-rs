param([string]$Out = (Join-Path $PSScriptRoot '../../../../BMP-QA'),
      [string]$Work = (Join-Path $env:TEMP 'bmp-regression-build'),
      [switch]$RunnerOnly)
$ErrorActionPreference='Stop'
$root=(Resolve-Path "$PSScriptRoot/../..").Path
$Out=[IO.Path]::GetFullPath($Out)
$Work=[IO.Path]::GetFullPath($Work)
$ref='8f3d1f3924892a706c91927c481531782624ed46'
if (!$env:CARGO_TARGET_DIR) {$env:CARGO_TARGET_DIR="$Work/target"}
if (!$env:CARGO_ENCODED_RUSTFLAGS) {$env:CARGO_ENCODED_RUSTFLAGS="-L$([char]31)$root/windows-x64"}
function Write-Source($path,$content) {[IO.File]::WriteAllText($path,$content,[Text.UTF8Encoding]::new($false))}
function Compile-Tool($name,$dest) {
    cargo build --locked --release -p bmp --bin $name
    if ($LASTEXITCODE) {throw "cargo $name"}
    Copy-Item "$env:CARGO_TARGET_DIR/release/$name.exe" $dest -Force
}
New-Item -ItemType Directory -Force $Out,"$Out/bin",$Work | Out-Null
if (!$RunnerOnly) {
    $id=[guid]::NewGuid().ToString('N').Substring(0,8)
    $snapshot="$Work/$id"
    New-Item -ItemType Directory "$snapshot/ref","$snapshot/poc" | Out-Null
    git -C $root archive --format=tar -o "$snapshot/ref.tar" $ref
    if ($LASTEXITCODE) {throw 'git archive'}
    tar -xf "$snapshot/ref.tar" -C "$snapshot/ref"
    if ($LASTEXITCODE) {throw 'tar'}
    $files=git -C $root -c core.quotepath=false ls-files --cached --others --exclude-standard -- Cargo.toml Cargo.lock crates docs HD translations tests
    if ($LASTEXITCODE) {throw 'git ls-files'}
    $hashes=foreach ($rel in $files) {
        if (![IO.File]::Exists("$root/$rel")) {continue}
        $path="$snapshot/poc/$rel"
        [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($path)) | Out-Null
        [IO.File]::Copy("$root/$rel",$path)
        "$rel $((Get-FileHash -LiteralPath $path).Hash)"
    }
    Write-Source "$snapshot/sources.txt" ($hashes -join [char]10)
    Write-Source "$Work/last.txt" $snapshot
    foreach ($side in 'ref','poc') {
        $src="$snapshot/$side/crates"
        $season="$src/bmp-game/src/season.rs"
        $code=[IO.File]::ReadAllText($season)
        $a=$code.IndexOf('type ClubEnd =')
        $b=$code.IndexOf('/// Two managers of clubs',$a)
        if ($a -lt 0 -or $b -lt $a) {throw 'Headless fixture missing'}
        $fixture=$code.Substring($a,$b-$a).Replace('self.turns += 1;', 'checkpoint("office",state,Some(qa_rng)); self.turns += 1;').Replace('self.titles.push(title);','if title==Title::SeasonEnd {checkpoint("final",state,None);} self.titles.push(title);')
        $fixture=$fixture.Replace('crate::match_report::of_club(state, club, &[0; 38])','None').Replace('_: &mut Rng,','qa_rng: &mut Rng,').Replace('impl SeasonUi for Headless {','impl SeasonUi for Headless {
        fn matchday_results(&mut self,s:&mut GameState,_:&mut Runtime,r:&mut Rng,_:u8,_:u8,_:bool) {checkpoint("match",s,Some(r));}')
        if (!$fixture.Contains('checkpoint("office"') -or !$fixture.Contains('checkpoint("final"') -or !$fixture.Contains('checkpoint("match"')) { throw 'Season interface changed' }
        $active = if ($side -eq 'ref') { '&crate::league_layout::MOD2026' } else { 'crate::mod2026::package_layout()' }
        $adapter = "fn qa_layout() -> &'static crate::league_layout::LeagueLayout { $active }"
        Write-Source $season ($code + [char]10 + $adapter + [char]10 + '#[allow(unused_variables,dead_code)] pub mod qa { use super::*; use crate::rng::NumberFormat; use bmp_formats::savegame::{HIGHSCORE_FILE_LEN,SaveGame};' + $fixture + [IO.File]::ReadAllText("$PSScriptRoot/probe.rs") + '}')
        $main="$src/bmp/src/main.rs"
        $load='let mana=bmp_formats::mana::ManaDat::parse(&std::fs::read("MANA.DAT").unwrap()).unwrap();'
        if ($side -eq 'poc') {
            $load='let root=std::env::current_dir().unwrap(); package::qa_activate(&root); let mana=package::mana().unwrap(); if package::asset("Stadien.zip").is_none(){hd::qa_ground(&root);}'
            [IO.File]::AppendAllText("$src/bmp/src/hd.rs",'
pub fn qa_ground(root:&std::path::Path){
    let mut v=pixel2::Venue::default();
    v.club=Some(0);
    assert!(v.profile().is_none());
    let image=pixel2::midfield(v,None);
    assert!(image.data().chunks_exact(4).any(|p| p[1]>p[0] && p[3]>0));
    image.save_png(root.join("generic.png")).unwrap();
}')
            [IO.File]::AppendAllText("$src/bmp/src/package/mod.rs",'pub fn qa_activate(root:&Path){activate(root,&std::env::var("QA_ID").unwrap(),false).unwrap();}')
        }
        $entry='fn main() -> ExitCode { if std::env::args().nth(1).as_deref()==Some("qa-probe") {'+$load+' bmp_game::season::qa::run(&mana);return ExitCode::SUCCESS;}'
        Write-Source $main ([IO.File]::ReadAllText($main).Replace('fn main() -> ExitCode {',$entry))
        Push-Location "$snapshot/$side"
        try {Compile-Tool bmp "$Out/bin/$side.exe"} finally {Pop-Location}
    }
    Copy-Item "$root/tests/mod2026/playthrough_endless.port.txt" "$Out/bin/play.txt"
    Copy-Item "$root/tests/mod2026/office_2026.port.txt" "$Out/bin/office.txt"
    Write-Source "$Out/bin/build.txt" "1.4.0 $ref | POC $(git -C $root rev-parse HEAD) + working tree SHA256 $((Get-FileHash "$snapshot/sources.txt").Hash)"
}
$snapshot=Get-Content "$Work/last.txt" -Raw
Push-Location "$snapshot/poc"
try {
    New-Item -ItemType Directory -Force crates/bmp/src/bin | Out-Null
    Copy-Item "$PSScriptRoot/runner.rs" crates/bmp/src/bin/regression.rs
    Compile-Tool regression "$Out/BMP-QA.exe"
} finally {Pop-Location}
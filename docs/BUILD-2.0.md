# Windows-Build 2.0.0

Die folgende Anleitung gilt für den portablen Zweig Mod_2026-2.0. Der bisherige allgemeine README-Text beschreibt auch andere Startwege und Plattformen.

## Voraussetzungen

Windows x64, MSVC-Buildtools mit Windows SDK, Rust stable (Edition 2024), Python 3.10 oder höher. Für den lokalen Build wurde Rust 1.91.1 für das Spiel verwendet. Das Editorprojekt hat sein eigenes Cargo.lock und wird separat gebaut. Verwende für den Editor eine zu seinem Lockfile passende aktuelle stabile Toolchain. Für die portable Ausgabe SDL2.dll und SDL2-LICENSE.txt der x64-Laufzeit in einen gemeinsamen Quellordner legen. Die Linkbibliothek liegt in windows-x64. Das Zielverzeichnis darf noch nicht existieren.

```powershell
$env:CARGO_ENCODED_RUSTFLAGS = "-L$([char]31)$PWD/windows-x64$([char]31)-Ctarget-feature=+crt-static"
cargo build --release --locked -p bmp --bin bmp --features windows-portable
Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
cargo build --release --locked --manifest-path tools/editor/Cargo.toml
python tools/package_poc.py target/release/bmp.exe ../BMP-Windows D:/SDL2-x64
```

Cargo erzeugt intern bmp.exe. Das Paketwerkzeug liefert sie als bmp2026.exe mit integriertem Classic-Import aus. Die Befehle setzen ein Repository ohne Umleitung des Cargo-Zielordners voraus. Für abweichende Pfade den ersten Parameter sowie `--editor <Pfad>` anpassen. Das Skript übernimmt alle fünf freigegebenen Spielpakete, erstellt den HD-Index, generiert die Szenendaten und prüft jedes Paket mit dem ausführbaren Spiel. Für den normalen Build ist kein externer Porträtordner nötig. Der optionale zusätzliche Positionsparameter vor dem SDL-Ordner ist für einen Neuaufbau der deutschen Vorlage vorgesehen. Dafür benötigt der Generator zusätzlich Pillow und die eigenen Porträtquellen.

## Tests

```powershell
cargo test --release --locked -p bmp-game --lib
cargo test --release --locked -p bmp-formats preferences::
$env:CARGO_ENCODED_RUSTFLAGS = "-L$([char]31)$PWD/windows-x64$([char]31)-Ctarget-feature=+crt-static"
cargo test --release --locked -p bmp --bin bmp --features windows-portable -- settings:: hd::match_card:: package:: game::live_match:: game::home:: hd::wide:: game::disk:: lang:: game::office:: game::training:: game::squad_screen:: game::scene_pool:: game::goal_scene::
Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
$env:BMP_EDITOR_TEST_ROOT = (Resolve-Path ../BMP-Windows).Path
cargo test --release --locked --manifest-path tools/editor/Cargo.toml
```

Der Editor prüft die realen Pakete bei gesetztem BMP_EDITOR_TEST_ROOT an temporären Kopien. Für die sonst übersprungenen Tests eine Wegwerfkopie mit einem per --import-classic importierten bmp-…-Paket anlegen. BMP_EDITOR_IMPORT_TEST zeigt auf diesen Ordner, BMP_IMPORT_SOURCE auf die eigene Originalinstallation, BMP_GRASS_PREVIEW auf eine beschreibbare Ausgabedatei. Im Editor-Testbefehl `-- --include-ignored` anhängen. Keine persönlichen Archive in den Quellbaum kopieren.

Die Präsentationstests benötigen BMP_CARD_ROOT (Spielordner), BMP_CARD_ID (Paket) und BMP_CARD_EXPORT (bestehender Ausgabeordner). Für jeden Durchlauf einen eigenen Prozess starten, da die Aktivierung global ist. Als Testfilter nach `--` jeweils `--ignored --exact game::live_match::tests::package_cards_classic` und `--ignored --exact hd::match_card::tests::package_cards` verwenden.

## Lokaler Prüfstand Windows x64

| Prüfung | Beobachtung |
|---|---|
| bmp-game | 656 bestanden, ein manueller Balancing-Bericht ausgelassen |
| Auswahl im Spielprogramm | 66 bestanden, zwei Bildexporttests separat ausgeführt |
| Grafikausgabe | graphics_modes_sdl mit SDL_VIDEODRIVER=dummy separat bestanden. Fenster, Vollbild, Scanlines und 4:3 / 16:9. |
| Präsentationen | Zwei Testprozesse pro Land, alle zehn erfolgreich |
| Editor | 26 bestanden einschließlich Import, Wappenpalette, Sicherung und Paketkopien |
| Rückwärtskompatibilität | Übernahme von Italien, Sprache, Scanlines und Breitbild aus den früheren Einstellungen. Beim zweiten Start hatte die zentrale Auswahl Vorrang. |
| Bildprüfung | [Aktuelles Startmenü und Länder](qa/Final.md), [Entwicklungsvergleiche](qa/README.md) |

Die Prüfung ist keine plattformübergreifende Abnahme. Für einen erneuten Langzeitvergleich die Anleitung im Repository unter tools/regression beachten. Der historische Bericht bezieht sich auf einen früheren Quellstand.

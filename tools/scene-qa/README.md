# Szenenlabor · Pixel-HD Build 005

Das Windows-Werkzeug zeigt dieselbe Szene in Classic, Pixel-HD 005 und dem eingefrorenen Build 004. Mit **5** stehen die beiden HD-Builds nebeneinander. **K** öffnet die acht Titelentscheidungen von 005. Der Spielstand bleibt unangetastet.

[Übergabe für die Integration](../../uebergabe.md) · [Schnittstelle](interface.md) · [Alle Tasten](Anleitung.txt)

## Windows x64

Benötigt werden PowerShell 7 in einer x64 Developer-Umgebung von Visual Studio, C++-Buildtools, Windows SDK und Rust mit dem MSVC-Ziel. Der Spielordner muss eine passende `SDL2.dll` (x64) und die eigenen Daten in `data/PIC` und `data/TORE` enthalten. Das Repository stellt die SDL2-Importbibliothek, die Trikotdaten und die Laborschrift bereit.

Im Stammverzeichnis des Branches `SpielszenenHD` ausführen. Den Pfad zu deinem installierten Spiel anpassen.

```powershell
$Game = 'D:\Spiele\BMP'
./tools/scene-qa/Build.ps1 -Game $Game -Test
& './out/Spielszenen/Spielszenen-Debug.exe'
```

Ohne `-Test` entfällt der Prüflauf. Mit `-Destination` wählst du einen anderen Ausgabeordner. Die Anwendung merkt sich den Datenpfad beim ersten Build. Bei einer vorhandenen INI bleibt er erhalten. Für einen anderen Datensatz kannst du `--data "$Game/data"` beim Start angeben. Persönliche Daten und Ergebnisse gehören nicht ins Repository.

Das Labor ist ein eigener Cargo-Workspace. Der normale Build des Spiels baut es nicht mit. Die Ordnerauswahl nutzt Windows-APIs. Für Linux gibt es hier keinen getesteten Labor-Build.

## Ausprobieren

| Taste | Funktion im Labor |
|---|---|
| 1 / 2 / 3 | Classic, aktueller Build, Vorgänger |
| 4 / 5 / X | Classic mit 005, 004 mit 005, Seiten tauschen |
| I / M | Zwischenbilder umschalten, Spielrichtung spiegeln |
| B / A | Tribünen ansehen, Auslastung ändern |
| E / F / T | Wettbewerb, Finalstadion, Wetter |
| J / H | Torjubel umschalten, direkt zum Jubel |
| K | Titelvorschau mit sichtbarem Build 005 öffnen oder schließen |

In der Titelvorschau wählt **E** den Wettbewerb, **S** lost eine passende Szene aus und **1–8** starten eine bestimmte Variante. **V** blendet die Bedienung aus, **H** springt vor den Abpfiff. **R** wiederholt denselben Ablauf. **Esc** kehrt sofort zur vorherigen Szene zurück. Die Laborbelegung unterscheidet sich von den Spieltasten.

![Acht Titelentscheidungen mit Jubel, Gegnerreaktionen und Auswechselspielern](vorschau/Titel.png)

![Finalstadien Berlin, Wembley, Sevilla und Prag](vorschau/Finalstadien.png)

## Automatische Prüfung

`-Test` führt die Rust-Tests, die Ansichts- und Stadientests, die Titel- und Jubeltests, den Szenenvolltest und einen verborgenen Fensterstart aus. Für den vollständigen Durchlauf ist ein regulärer 1.3.0-Datensatz mit u. a. `2.T`, Toren und Chancen nötig. Die Berichte und Screenshots entstehen unter `out/Spielszenen`. Die animierte Triple-Vorschau wird dort lokal als `Screenshots/Build-005/Titel/Triple.png` erzeugt.

Die älteren Stilbilder und Quellen aus der ersten Laborfassung sind kein Bestandteil der aktiven Vergleichsauswahl. Der laufende Renderer liegt in [src/pixel2](src/pixel2), die Vergleichsreferenz in [src/build004](src/build004). Die verwendete Schrift Inconsolata steht unter der [SIL Open Font License](Assets/Inconsolata-OFL.txt).

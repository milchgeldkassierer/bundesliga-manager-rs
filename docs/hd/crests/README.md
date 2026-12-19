# Vereinswappen in Mod 2026

Mit **Tab** wechselst du im laufenden Spiel zwischen Classic und HD. Beide Ansichten verwenden dasselbe optionale Paket im HD-Ordner. Classic zeigt die Wappen mit 76 × 76 Pixeln in der Spielpalette. HD zeichnet sie für die aktuelle Fenstergröße neu. Das Seitenverhältnis bleibt erhalten, die freien Flächen sind weiß.

## Vergleich

Beide Spalten zeigen denselben Spielstand. Ein Klick öffnet die Aufnahme in voller Größe.

| Ansicht | Classic | HD |
| --- | --- | --- |
| Vereinsauswahl | [![Vereinsauswahl in Classic](Vereine-Classic.png)](Vereine-Classic.png) | [![Vereinsauswahl in HD](Vereine-Modern.png)](Vereine-Modern.png) |
| Managerbüro | [![Büro in Classic](Buero-Classic.png)](Buero-Classic.png) | [![Büro in HD](Buero-Modern.png)](Buero-Modern.png) |
| Live-Spiel | [![Live-Spiel in Classic](Live-Classic.png)](Live-Classic.png) | [![Live-Spiel in HD](Live-Modern.png)](Live-Modern.png) |

Die Aufnahmen zeigen das [mitgelieferte Wappenpaket](../../../HD/Wappen.zip) mit 199 SVGs und einer PNG für LNZ Tscherkassy. Das [Quellenverzeichnis](sources.json) dokumentiert die verwendeten Vorlagen. Die Vereinszeichen gehören ihren jeweiligen Rechteinhabern. Die Projektlizenz gilt nicht automatisch für die Wappen. Das Spiel lädt keine Wappen aus dem Netz.

## Eigenes Paket erstellen

1. Lege die gewünschten SVG- oder PNG-Dateien in einen Ordner. Der Dateiname beginnt mit der dreistelligen Vereins-ID aus dem Quellenverzeichnis, etwa `014_Werder.svg` oder `147.png`. Für einen Test genügt ein einzelner Verein.
2. Optional kannst du in diesem Ordner eine `manifest.json` mit Quellenangaben hinterlegen. Beispiel für die Struktur ist `[{"id":"014","name":"SV WERDER BREMEN","sourceUrl":null}]`. Der Name muss mit der Mod-Datenbank übereinstimmen.
3. Sichere ein vorhandenes `HD/Wappen.zip`. Führe im Projektverzeichnis mit Python 3 den Befehl `python tools/pack-crests.py ../SVG_Logos` aus. Ersetze den letzten Parameter durch deinen Ordner. Das Skript überschreibt das bisherige Archiv.
4. Kopiere `Wappen.zip` in den vollständigen `HD`-Ordner neben der ausführbaren Datei und starte das Spiel neu. Entferne das Archiv, um wieder durchgehend die bisherigen Bilder zu sehen.

Verwende nur vertrauenswürdige lokale Bilddateien. Fehlende Einträge und im Editor veränderte Wappen behalten ihre bisherige Darstellung. Spielstände und die logischen VGA-Bilder bleiben unverändert.

## Hinweise zur Integration

- Das ZIP enthält eine UTF-8-Datei `info.json` mit `format` = `bmp-crests`, `version` = 1 und dem Array `clubs`. Jeder Eintrag enthält `id`, `name`, `file` und optional `source`. Unter `clubs/` liegen die Bilder mit dreistelliger ID, etwa `clubs/014.svg`. Der Leser begrenzt jeden Eintrag auf 2 MiB und alle Bilder zusammen auf 32 MiB entpackt.
- Die Zuordnung folgt dem festen Vereinsslot. Die Bildnummern 80 bis 143 gehören zu den Slots 0 bis 63, 300 bis 435 zu 64 bis 199. Die Tabellenposition spielt keine Rolle.
- [Der Renderer](../../../crates/bmp/src/hd/crests.rs) legt die Classic-Pixel in der 2×-Anzeigeebene ab. Die HD-Ebene führt die Vereins-ID und die Bildkoordinaten durch die Kopien im Grafikpuffer mit. Pro Skalierung hält der Renderer bis zu 32 HD-Wappen vor. Bei einem Größenwechsel baut er den Cache neu auf.
- `cargo test -p bmp hd::crests` prüft die Zentrierung, die Palette und ein kleines Testarchiv. Mit dem vollständigen Testpaket aus den Screenshots prüft `cargo test -p bmp hd::crests::tests::all_clubs -- --ignored` alle 200 Slots. Für eine PNG-Übersicht kann die Umgebungsvariable `BMP_CREST_QA` auf eine Ausgabedatei zeigen.

[Zurück zum HD-Vergleich](../README.md)

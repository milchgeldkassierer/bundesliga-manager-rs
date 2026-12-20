# Vereinswappen für Mod 2026 unter Windows

Die optionale Datei `HD/Wappen.zip` liegt neben den übrigen HD-Ressourcen.
Für Änderungen das Spiel schließen. Fehlt das Paket, verwendet das Spiel
die bisherigen Wappen. Spielstände, MANA.DAT und PIC bleiben unverändert.

## Inhalt

- `info.json` in UTF-8 enthält `format` = `bmp-crests`, `version` = 1 und
  die Liste `clubs`. Jeder Eintrag enthält `id`, `name`, `file` und `source`.
- Die Vereins-ID ist der feste Slot aus dem Mod. Die Bildnummern 80 bis
  143 gehören zu den Slots 0 bis 63, 300 bis 435 zu 64 bis 199.
- Beispiel für eine Datei im ZIP ist `clubs/014.svg`. Für LNZ Tscherkassy
  ist `clubs/147.png` hinterlegt. Bei einem Formatwechsel auch `file`
  anpassen. Pro Eintrag maximal 2 MiB und insgesamt maximal 32 MiB entpackte
  Grafikdaten. Das Spiel lädt keine externen SVG-Verweise.
- Paket neu erzeugen mit `python tools/pack-crests.py ../SVG_Logos` im
  Projektverzeichnis. Das Skript nutzt die gelieferten Dateien mit
  dreistelliger ID, den JSON-Quellennachweis und die Vereinslisten in
  `docs/mod2026/data`. Beim Austausch vorhandener Grafiken die Quellen
  aktualisieren. Die Rechte der jeweiligen Urheber bleiben unberührt.

## Darstellung

Der Renderer setzt die Bildfläche proportional und zentriert auf Weiß.
HD rastert bei der aktuellen Fenstergröße und hält bis zu 32 Wappen im
Cache. Classic nutzt 76 × 76 Pixel und die indizierte Palette des Mods.
Die logische VGA-Grafik bleibt für Spielmechanik und Editor erhalten.
Geänderte Vereinsbilder haben Vorrang vor den Wappen aus dem Paket.

Der Test `cargo test -p bmp hd::crests` prüft das vollständige Paket.
Mit der Umgebungsvariable `BMP_CREST_QA` kann dabei ein PNG-Dateipfad
für die Gesamtübersicht angegeben werden.

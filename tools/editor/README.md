# BMP2026Eddi 2.0

[Handbuch für Paketautoren](HANDBUCH.md)

Paket-, Kader-, Grafik-, Stadion- und Szeneneditor für **Bundesliga Manager Professional 2.0** (`bmp-data/2` & `bmp-assets/2`).

## Saisonwechsel

Unter **Pakete → Saisonwechsel** eine Folgesaison mit Abschlusstabellen, CSV-Import, Auf- und Abstieg und Relegation vorbereiten. Anschließend Transfers bearbeiten und die Kopie mit dem Spiel prüfen. Siehe [Anleitung und CSV](HANDBUCH.md#14-saisonwechsel).

## Paket-Assistent

Unter **Pakete** entweder **Neu ohne Vorlage** mit den im Editor eingebauten fiktiven Daten wählen oder ein Paket öffnen und **Neu aus Vorlage** anklicken. Der [Assistent](HANDBUCH.md#13-paket-assistent) führt in sechs Schritten durch die Erstellung. [Komplette Kader](HANDBUCH.md#vollständige-kader-per-csv) lassen sich für einzelne Vereine oder alle 64 Slots per CSV ersetzen. Der Paketlader prüft den Entwurf vor der Installation.

## Werkstatt

Direktstart mit `BMP2026Eddi.exe --workshop`. [Vereinsprofil, Transfers, Ligaplan, Spielvorschau, Prüfung, CSV und Sicherungen](HANDBUCH.md#12-werkstatt) verwenden den aktuellen Paketentwurf.

## Funktionen

- **Paketverwaltung:** Alle `.bmpdata`-Pakete (aktiv, deaktiviert, fehlerhaft) auflisten, über `manifest.enabled` + `.disabled` umschalten, sicher speichern (`.bak` + Konfliktschutz) oder unter neuer ID kopieren.
- **Datenbearbeitung:** Vereine, Kader (inkl. festem Alter und festem starkem Fuß `L` / `R` / `L+R`), internationale Vereine, Trikots, Verbände, Wettbewerbe und Präsentationsdaten (Format 2).
- **Managerporträts:** Bis zu 26 zusätzliche Porträts pro Paket (`managers/05.webp`..`30.webp`) mit Vorschau.
- **Grafiken & Wappen:** Verein ↔ Wappen Navigation, PNG/WebP/SVG Import/Export, Atlas-Ausschnitt-Ersetzung, Classic-Paletten-Erhalt, automatische `bmp-assets/2` CRC32-Manifestpflege.
- **Szenenanalyse** mit Filmstreifen, Spuren, Nachbarbildern, Kontakt- und Sprungmarken, Poolprüfung sowie Mannschafts- und Stadionwahl. Siehe [Handbuch, Kapitel 9](HANDBUCH.md#9-szeneneditor).
- **Stadion- & Szeneneditor:** `Stadien.zip` v2 mit Live-Vorschau sowie `assets/General/scenes.zip` mit Classic/HD/Pixel-HD-Vergleich.
- **Sprachen:** Deutsch, Englisch, Italienisch.

## Classic

Mit `BMP2026Eddi.exe --classic` direkt zur Classic-Verwaltung wechseln. Der Editor muss neben `bmp2026.exe` liegen. Als Quelle den Originalordner eintragen oder BMMAIN.EXE auswählen. Je nach Auswahl werden nur die Grafiken mit Schriften, zusätzlich die Vereinsdaten oder nur die Vereinsdaten importiert. Torszenen lassen sich getrennt umschalten. Archive werden erst bei Bedarf geprüft. Ergebnisse stehen nach dem Import im Reiter Pakete und unter Classic.

## Verwendung

1. `BMP2026Eddi.exe` starten (oder direkt mit Pfad: `BMP2026Eddi.exe "C:\Pfad\zum\BMP2-Ordner"`).
2. Falls der Editor im Spielordner neben `data/packages` liegt, wird der Ordner automatisch geöffnet.
3. Alle Details zu Dateiformaten, Validierung und Schnittstellen stehen in [`interface.md`](interface.md).

## Bauen & Testen

```bash
cargo test --release --locked
cargo build --release --locked
```

> Hinweis: Dieses Paket enthält keine Originalspieldaten und keine Spielstände.

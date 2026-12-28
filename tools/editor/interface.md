# BMP2026Eddi 2.0 — Schnittstellen- und Formatbeschreibung (`interface.md`)

**BMP2026Eddi 2.0** ist der Paket-, Grafik-, Stadion- und Szeneneditor für **Bundesliga Manager Professional 2.0** (`bmp-data/2` und `bmp-assets/2`).
Die Anwendung ist in Rust (`eframe`/`egui`) geschrieben und unterstützt **Deutsch (DE)**, **Englisch (EN)** und **Italienisch (IT)**.

---

## 1. Spielordner & Verzeichnisstruktur

Beim Öffnen eines Spielordners (oder automatisch, wenn `BMP2026Eddi.exe` neben `data/packages` liegt) liest der Editor:

```text
<Spielordner>/
├── data/
│   └── packages/
│       ├── <id>.bmpdata           # Datenpaket (ZIP, Schema bmp-data/2)
│       ├── <id>.disabled          # Optionale Deaktivierungs-Markerdatei
│       └── <id>.<zufall>.bmpdata.bak       # Automatische Sicherung vor Überschreiben
├── assets/
│   ├── HD/
│   │   ├── manifest.json          # Asset-Manifest (Schema bmp-assets/2, Größe + CRC32)
│   │   └── ...                    # Gemeinsame HD-WebP-, SVG- und Font-Assets
│   ├── General/
│   │   └── scenes.zip             # Gemeinsame Spielszenen (TORE/<n>.<kind>, ANZAHL)
│   └── Classic/
│       └── *.zip                  # Importierte Classic-Asset-Archive (8-Bit indiziertes PNG)
├── settings.ini                  # [Assets] classic und szenen
└── saves/
    └── <id>/                      # Karrierespielstände je Paket-ID (nur lesend geprüft!)
```

> **Sicherheitshinweis:** Spielstände unter `saves/` werden vom Editor niemals verändert oder gelöscht. Originalspieldaten und persönliche Spielstände gehören nicht in das weitergebbare Editorpaket.

---

Die Bundesliga-Datei bundesliga-26-27.bmpdata verwendet weiterhin mod2026 als interne Kennung. Der ältere Dateiname mod2026.bmpdata bleibt lesbar.

## 2. Datenpakete (`.bmpdata`, Format 2)

### 2.1 Erkennung & Aktivierungszustand
- Alle `.bmpdata`-Dateien in `data/packages/` werden aufgelistet — auch **deaktivierte** und **fehlerhafte** Pakete (inklusive konkreter Validierungsfehlermeldung).
- Beide im Spiel unterstützen Deaktivierungsverfahren werden erkannt und beim Umschalten synchronisiert:
  1. `manifest.json` → `"enabled": false`
  2. Sidecar-Datei `<id>.disabled` neben `<id>.bmpdata`
- Beim Aktivieren wird `manifest.enabled = true` gesetzt und eine vorhandene `.disabled`-Datei entfernt.
- Beim Deaktivieren wird `manifest.enabled = false` gesetzt und `<id>.disabled` angelegt.

### 2.1.1 Kompatibilität und Werkstatt

Spiel und Editor lesen den Kopf über `crates/bmp/src/package/compat.rs`. Vor dem Entpacken der Nutzdaten gelten höchstens 65.536 Bytes für das Manifest, Container 1 oder 2, Datenformat `"1.0"` und die Mindestversion `"2.0.0"` als Vorgabe für Altbestände. Die genauen Regeln stehen im [Datenvertrag](../../DATAFORMAT.md#datenformat-und-mindestversion).

`BMP2026Eddi.exe --workshop` öffnet die Werkstatt. Die temporäre Installation übernimmt die Spielbinärdatei und SDL2 neben dem Editor, die gemeinsamen HD-Ressourcen, Texte und den aktuellen Entwurf. Die Paketprüfung verwendet `poc-check <id>`, der Testlauf `poc-run <id>`. Die Erweiterung `poc-check <id> --card <maske> "<titel>" wide` schreibt eine neue `editor-card.png` mit 1280 × 720 Pixeln. Für 960 × 720 den letzten Parameter weglassen. Die Masken 0, 1, 2, 4, 8, 16 und 28 stehen für Liga, Meister, nationalen Pokal, Champions League, Conference League, Europa League und die drei internationalen Pokale zusammen. Die Relegationsvorschau verwendet die Ligakarte mit eigener Beschriftung.

### 2.1.2 Saisonwechsel

`src/studio/wizard/season.rs` sortiert die bisherigen Slots nach Liga und Rang. Jede bestätigte Ligagrenze tauscht die direkte Zahl der Auf- und Absteiger plus gegebenenfalls den Relegationssieger. Die neue Slotfolge entsteht gleichzeitig für alle Ligen. `studio::reorder` führt diese Permutation in einer Kopie für Vereine, Kader, Trikots, Wappen, optionale Stärkedaten und Stadion-IDs aus. Internationale Slots bleiben bestehen.

`competitions.startYear` wird pro Paket geladen. Der moderne Karrierestart und das Alter am 1. Juli beziehen sich auf dieses Jahr. `poc-check` gibt `startYear` und `age0` für die Kontrolle des ersten Spielerplatzes aus. Das CSV-Format für die Eingabe ist im [Handbuch](HANDBUCH.md#14-saisonwechsel) erläutert.

### 2.1.3 Assistent und Kaderersatz

`Package::fictional()` liest `tools/editor/assets/fiktiv-2026.bmpdata` mit `include_bytes!` aus dem Editor. Der reguläre ZIP-Leser und die Versionsprüfung gelten auch für diese Daten. Die Normalisierung auf den aktuellen Container und die Paketvalidierung erfolgen vor dem Öffnen des Assistenten. Beim Wechsel der unterstützten Datenversion die eingebettete Datei zusammen mit dem Lader aktualisieren und `fictional_draft_without_installed_packages` mit einem aktuellen Spielverzeichnis als `BMP_EDITOR_TEST_ROOT` ausführen. Die Datei gehört zum Editor-Build und wird im Windows-Paket nicht als eigene Liga installiert.

`src/studio/wizard.rs` verwaltet eine isolierte Paketkopie. Der Assistent normalisiert die Vorlage, setzt eine neue Identität und übernimmt keine Spielstände. Abschlussprüfung und Kartenvorschau laufen in einer temporären Installation. Ein Wechsel zu früheren Schritten verwirft die Prüffreigabe. Die Ausgabe verwendet `Package::write_copy` mit Kollisionsschutz. Es entsteht kein eigener Dateityp.

`src/studio/tables.rs` trennt das Bearbeiten vorhandener Zeilen vom vollständigen Ersetzen der Spielerlisten. Beim Ersetzen werden zuerst alle CSV-Zeilen nach Slot und Index gruppiert und geprüft. Erst danach wird der neue Entwurf zur Bestätigung angeboten. Der Vertrag von `squads.json` bleibt unverändert. [Spalten und Beispiele](HANDBUCH.md#vollständige-kader-per-csv)

### 2.2 Format-2-Normalisierung & Erhalt unbekannter Einträge
- Bestehende Format-1-Pakete können eingelesen und beim Speichern automatisch nach **Format 2** überführt werden:
  - `manifest.json`: `"format": "bmp-data"`, `"version": 2`
  - `competitions.json`: `"formatVersion": 2`
  - `clubs.json`: abgeleitetes Feld `"league"` wird entfernt; alte `"table_*"`-Felder werden nach `"previousTable"` migriert.
- Unbekannte unterstützte Einträge im ZIP-Archiv (z. B. `presentation/*`, `Wappen.zip`, `Stadien.zip`, `managers/*`, Fotos) bleiben beim Speichern unverändert erhalten.

### 2.3 Transaktionales Speichern & Konfliktschutz
Vor dem Ersetzen einer `.bmpdata`-Datei führt der Editor aus:
1. Vollständige Schemavalidierung (ID-Format `a-z0-9-`, max. 40 Zeichen; Name max. 64 Zeichen; 64 nationale Vereine; 136 internationale Vereine; 20 Spieler je Verein; gültige JSON-Strukturen).
2. Konfliktprüfung über Dateigröße und Zeitstempel (`mtime`): Wurde die Datei extern geändert, wird das Speichern abgebrochen.
3. Schreiben in eine temporäre Datei und vollständige Wiederlese-Validierung.
4. Anlegen einer Sicherung (`<id>.<zufall>.bmpdata.bak`) und atomares Ersetzen.
5. **Kopie unter neuer ID:** Erzeugt `<neue-id>.bmpdata` mit neuer `id` und neuem Anzeigenamen; das Quellpaket und dessen `saves/<quell-id>` bleiben vollständig unangetastet.
6. **Karriere-Warnung:** Werden bei einem Paket mit vorhandenen Spielständen (`*.MAN` oder `Ligaprofil.json` in `saves/<id>`) Vereinsidentitäten oder die Ligastruktur geändert, warnt der Editor ausdrücklich und bietet das Speichern als Kopie unter neuer ID an.

### 2.4 Bearbeitbare JSON-Dateien im Paket
| Datei | Inhalt |
|---|---|
| `manifest.json` | `format`, `version`, `dataFormatVersion`, `minBmpVersion`, `id`, `name`, `enabled`, `managerPortraits`, optionale Metadaten |
| `clubs.json` | 64 nationale Vereine (Name, Stadt, Stadion, Kapazität, Farben, Finanzen, `previousTable`) |
| `squads.json` | 64 Kader à 20 Spieler (Name, Position, `birth_date`, optional `age`, `market_value_eur`, optional `foot`) |
| `foreign.json` | 136 internationale Vereine (Name, Verband, Stärke, Farben) |
| `kits.json` | Trikotsätze (Heim/Auswärts, Muster, Farben) |
| `coefficients.json` | UEFA-5-Jahres-Wertung der Verbände |
| `competitions.json` | Ligaaufbau (1./2./3. Liga, Auf-/Abstieg, Relegation), Pokal, internationale Startplätze (`formatVersion: 2`) |
| `presentation/pre-match.json` | Präsentationsdaten vor Spielbeginn mit optionaler flagSvg, flagExtendEdges (16:9) und leagueTitleOffsetY von -100 bis 100 |

### 2.5 Feste Spielerwerte: Alter & Spiel-Fuß (`foot`)
In `squads.json` unterstützt jeder Spielereintrag neben `birth_date` (`YYYY-MM-DD`) und `market_value_eur` nun zwei optionale Felder:

```json
{
  "name": "Muster Spieler",
  "position": "MF",
  "birth_date": "2001-07-01",
  "age": 25,
  "market_value_eur": 8000000,
  "foot": "L+R"
}
```

- **`age`** *(optional, Ganzzahl 15–45)*: Direktes festes Startalter. Der Editor synchronisiert Alter und `birth_date` (Stichtag `2026-07-01`).
- **`foot`** *(optional, `"L"` | `"R"` | `"L+R"`)*: Fester starker Fuß bzw. Beidfüßigkeit. Fehlt das Feld oder ist es leer, bleibt das klassische zufällige Auslosen im Spiel unverändert aktiv.
- **Spielintegration (`crates/bmp-game`):** `squad_insert_player` übernimmt `foot` nach `player_init_random_attrs` direkt in die Attribut-Bits 4–5 (`1 = L`, `2 = R`, `3 = L+R`), ohne die RNG-Ziehung anderer Spieler zu verändern. Bestehende Pakete ohne `foot` bleiben 100 % kompatibel.

---

## 3. Managerporträts (`managers/05.webp` .. `30.webp`)

- Pro Paket können bis zu **26 zusätzliche Managerporträts** (Plätze **5 bis 30**) verwaltet werden.
- Importierte Bilder (PNG, WebP, JPEG, SVG) werden quadratisch zugeschnitten/skaliert und als `621 × 621` WebP unter `managers/<slot:02>.webp` abgelegt.
- `manifest.json["managerPortraits"]` wird beim Importieren und Entfernen automatisch synchron gehalten.

---

## 4. Grafiken, Wappen, Stadien & Szenen

### 4.1 Wappen (`Wappen.zip` im Paket)
- Direkte Navigation **Verein ↔ Wappen** (nationale und internationale Vereine).
- Import und Export von **PNG**, **WebP** und **SVG** (Rasterisierung über `resvg`/`tiny-skia`).
- Gegenüberstellung von HD-Wappen und Classic-Darstellung (`38 × 38`), sofern vorhanden.

### 4.2 Gemeinsame HD- & Classic-Assets (`assets/HD`, `assets/Classic`)
- Paketgebundene Pokale (`presentation/trophies.webp` in Format 1, fünf WebPs unter `presentation/trophies/` in Format 2) und gemeinsame HD-Assets können geöffnet, exportiert und ersetzt werden.
- **Sammelbilder (Atlanten):** Beim Bearbeiten eines Einzelmotivs wird nur der gewählte Ausschnitt ersetzt; alle anderen Motive im Atlas bleiben pixelgenau erhalten.
- **Classic-Paletten:** Beim Bearbeiten indizierter 8-Bit-Classic-PNGs bleibt die ursprüngliche Palettenreihenfolge (`PLTE`) unverändert erhalten; Farben werden auf die existierenden Indizes abgebildet, ohne Einträge zusammenzulegen oder umzusortieren.
- **Asset-Manifeste (`bmp-assets/2`):** Beim Speichern von HD-Assets aktualisiert der Editor automatisch Dateigröße und IEEE-CRC32 in `assets/HD/manifest.json` (inkl. Sicherung).

### 4.3 Stadioneditor (`Stadien.zip` Version 2)
- Bearbeitet alle Vereinsstadien sowie die vier Finalstadien (`dfb`, `champions`, `europa`, `conference`).
- Unterstützt modulare Tribünen (`stand`), benannte Architekturen, Farben, Rasenmuster (`turf`), Ebenen (`layers`) und geteilte Stadionprofile (mit Warnung und Ein-Klick-Duplizieren für vereinseigene Kopien).
- Vereinsvorschau und Stadioneditor nutzen den Pixel-HD-Renderer des Spiels. Das Panorama zeigt die vollen 1280 × 448 Pixel ohne Spieler. Die zwölf Ausbauansichten übernehmen den Bildausschnitt aus `hd/facilities.rs` mit sechs Pixeln Beschnitt oben und unten je Teilbild und dem Seitenverhältnis 138 zu 81. Die Classic-Bilder liegen im Importarchiv unter `stadium/009.png` bis `stadium/020.png`. Import und Austausch eigener Stadionbilder (`stands-0.webp` .. `stands-3.webp`).

### 4.4 Szeneneditor (`assets/General/scenes.zip` & Classic-Szenen)

- `src/scenes/analysis.rs` liest Ball-Sprites 142 bis 144 ohne den Schatten 145. Der Abstand zweier direkt benachbarter Positionen ist euklidisch und kameraunabhängig. Das Zielbild erhält die Warnung. Die Poolprüfung vergleicht Bilddaten ohne Ton und Autor sowie Folgen aus X/Y mit Lücken. Sie wertet keine Laufzeitwahrscheinlichkeiten aus.
- `src/scenes/preview.rs` lädt Namen über die Slots aus `clubs.json` und `foreign.json`. `scene_kits::pair_colours` löst die Trikotpaare aus `kits.json` auf. Die Stadionwahl stammt aus `Stadien.zip`. Ein Paketwechsel verwirft die Vorschaucaches.
- Nur der Editor setzt über `build.rs` das Rust-Flag `bmp_editor`. `profiles.rs` bindet das Paket für den jeweiligen Renderaufruf. `renderer.rs` liest die Track-Zuordnungen und zeichnet Einzelbilder und transparente Nachbarposen. Das Spiel behält seine statische Profilauswahl. Das Szenenformat bleibt unverändert.
- `BMP_EDITOR_TEST_ROOT` aktiviert den Durchlauf mit dem Windows-Paket. `BMP_EDITOR_CLASSIC_TEST` verweist optional auf ein lokal importiertes Classic-ZIP. Die Tests schreiben keine Änderungen ins Quellarchiv.

- Anbindung an `assets/General/scenes.zip` sowie die ausgewählten Classic-Szenen (`settings.ini, Bereich Assets`).
- Vergleichsansichten für **Classic**, **Classic + Pixel-HD** und **Pixel-HD**.
- Zeitleiste, Wiedergabe/Pause, FPS, Spiegeln, Frame kopieren/einfügen/löschen, interaktives Verschieben von Objekten und sicheres Zurückschreiben im unveränderten `BM-Ed1.3-WK`-Szenenformat (inkl. `.bak`-Sicherung und Validierung).

---

## 5. Build, Prüfung & Plattformstatus

| Plattform | Status | Hinweise |
|---|---|---|
| **Windows (x64)** | Gebaut & getestet | Lokaler Release-Build (`BMP2026Eddi.exe`) + automatisierte Tests gegen isolierte Kopien aller Pakete inkl. `bmp2026.exe poc-check` |
| **Linux (x64)** | CI vorbereitet | `.github/workflows/editor.yml` (`ubuntu-latest`, `cargo test --release --locked` & `cargo build --release --locked`) |
| **macOS (arm64/x64)** | CI vorbereitet | `.github/workflows/editor.yml` (`macos-latest`, `cargo test --release --locked` & `cargo build --release --locked`) |

### Lokal bauen
```bash
cd tools/editor
cargo test --release --locked
cargo build --release --locked
```

## Classic-Import

Reiter 8 ist `Classic`. Der Editor ruft `bmp2026.exe --import-classic <Pfad>` im Hintergrund mit getrennten Argumenten auf. Zusatzoptionen sind `--clubs`, `--clubs-only` oder `--classic-scenes`. Die Ausgabe ist in DATAFORMAT.md beschrieben. Archivliste und Auswahl verwenden `bmp2026.exe poc-assets` mit list, use, disable, classic-scenes oder hd-scenes. Der ausgewählte Spielordner muss für diese Aufrufe dem Installationsordner des Editors entsprechen.

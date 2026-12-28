# BMP 2.0.0 · Datenformat 1.0 im Container `bmp-data/2`

Ein **Datenpaket** ist ein ZIP-Archiv mit der Endung `.bmpdata`. Es legt die Ausgangsdaten einer Karriere fest. Das Spiel findet es unter `data/packages` neben `bmp2026.exe`. Für ein neues Land brauchst du keine eigene EXE. Das Regelprofil hat weiterhin drei Ligen und 64 nationale Vereine.

**Für Paketautoren** · [Versionen](#datenformat-und-mindestversion) · [Erste Kopie](#erste-kopie) · [Archivaufbau](#archivaufbau) · [Feldreferenz](#feldreferenz) · [Ligen](#ligazusammenstellung) · [Grafiken](#spielvorschau-und-trophäen) · [Prüfung](#paket-prüfen) · [Fehlersuche](#fehlersuche)

**Für Entwickler** · [Manifest](#vertrag-für-datenpakete) · [Generator](#ein-datenpaket-ohne-rust-build-erstellen) · [Classic-Import](#classic-import) · [Grenzen](#grenzen-des-prototyps) · [Stadionformat](Stadionformat.md)

## Erste Kopie

1. Spiel schließen. Im Editor `BMP2026Eddi.exe` die Bundesliga auswählen und eine Kopie mit ID `testliga-26` und Anzeigename „Testliga 26-27“ erzeugen. Danach ausdrücklich die Kopie öffnen.
2. Unter den Wettbewerben den Namen der ersten Liga ändern. Die interne Liga-ID zunächst beibehalten. In den Trikots beim ersten Verein die Heimfarbe ändern. Speichern und die Kopie erneut öffnen.
3. [Die Datei prüfen](#paket-prüfen). Im Startmenü die neue Zeile wählen. In einer neuen Karriere Ligatitel und Trikot prüfen. Die bestehende Bundesliga bleibt unter ihrer bisherigen ID erreichbar.
4. Zum Entfernen der Testvariante das Paket im Editor deaktivieren oder `testliga-26.disabled` danebenlegen. Die Spielstände bleiben unter `saves/testliga-26`.

### Dasselbe Beispiel ohne Editor

Das folgende vollständige Beispiel läuft im entpackten Spielordner mit Python 3.10 oder neuer. Als `testliga.py` speichern und einmal mit `python testliga.py` ausführen. Es übernimmt Wappen, Porträts, Quellenangaben und unveränderte Archiveinträge aus der mitgelieferten Bundesliga. Es erzeugt eine **Testkopie**, keine neu recherchierte Liga. Zum Test des generischen Stadions entfallen die Stadionprofile. Die Datei wird nur neu angelegt. Bei einem zweiten Aufruf schützt der Modus `x` den bestehenden Stand.

```python
import json
from pathlib import Path
import subprocess
from zipfile import ZipFile, ZIP_DEFLATED

root = Path(__file__).resolve().parent
packs = root / "data" / "packages"
target = packs / "testliga-26.bmpdata"
with ZipFile(packs / "bundesliga-26-27.bmpdata") as source:
    files = {path: source.read(path) for path in source.namelist()}

manifest = json.loads(files["manifest.json"])
manifest.update(id=target.stem, name="Testliga 26-27", enabled=True,
                description={"de": "Test mit blauen Trikots",
                             "en": "Test with blue shirts",
                             "it": "Prova con maglie blu"},
                stadiums=None)
files.pop("Stadien.zip", None)
rules = json.loads(files["competitions.json"])
rules["leagues"][0].update(name="Testliga", shortName="TESTLIGA", icon="TESTLIGA")
kits = json.loads(files["kits.json"])
kits[0]["home"]["shirt"] = "174CA6"
for path, value in [("manifest.json", manifest), ("competitions.json", rules),
                    ("kits.json", kits)]:
    files[path] = json.dumps(value, ensure_ascii=False, indent=2).encode("utf-8")

with ZipFile(target, "x", ZIP_DEFLATED) as archive:
    for path, data in files.items():
        archive.writestr(path, data)
result = subprocess.run([root / "bmp2026.exe", "poc-check", target.stem],
                        capture_output=True, encoding="utf-8")
if result.returncode:
    raise SystemExit(result.stderr or "Paketprüfung fehlgeschlagen")
print(result.stdout.strip())
```

Die Ausgabe muss unter anderem `"id":"testliga-26"`, als ersten Liganamen `Testliga`, `"shirt0":[23,76,166]` und `"stadiums":false` enthalten. Die Prüfung startet keine Karriere. Ein fehlgeschlagener Test lässt die neu erzeugte Datei zur Diagnose liegen.

## Datenformat und Mindestversion

Seit BMP2026 2.0.0 beschreibt das Manifest zwei unabhängige Anforderungen. Beide Werte sind **JSON-Zeichenketten**. Das Beispiel zeigt einen Ausschnitt aus dem Manifest.

```json
{
  "format": "bmp-data",
  "version": 2,
  "dataFormatVersion": "1.0",
  "minBmpVersion": "2.0.0"
}
```

| Feld | Bedeutung |
|---|---|
| `version` | Ganzzahl für den bisherigen Containeraufbau. Der Leser kennt 1 und 2, der Editor schreibt 2. |
| `dataFormatVersion` | Version des Datenvertrags als Haupt- und Nebenversion. Dieser Leser kennt 1.0. |
| `minBmpVersion` | Kleinste erforderliche Spielversion mit drei Zahlen. Gleichheit reicht. Der mitgelieferte Editor hat denselben Kompatibilitätsstand wie das Spiel. |

Die Prüfung vergleicht Zahlen von links nach rechts. 2.10.0 ist neuer als 2.9.0. Die Komponenten sind nichtnegative Dezimalzahlen ohne Vorzeichen, Leerzeichen, führende Nullen oder Versionszusätze. Ein JSON-Wert wie `1.0` ohne Anführungszeichen oder ein explizites `null` ist ungültig.

- **Altbestand** · Fehlt eines der Felder, gilt für dieses Feld der Startwert 1.0 bzw. 2.0.0. Laden verändert die Datei nicht. Beim nächsten Speichern oder Kopieren ergänzt der Editor fehlende Angaben. Generator und Classic-Import liefern sie ebenfalls mit.
- **Unverträgliche Pakete** · Das Spiel überspringt sie vor der Auswahl. Bleibt deswegen keine gültige Wahl, nennt es Paket und Grund. Der Editor meldet den Fehler beim Öffnen. `poc-check` prüft die Anforderung auch bei direkter Angabe der ID.
- **Paketpflege** · Neue Spieler, Trikots und Kader ändern die Formatversion nicht. Wenn ein Paket bei unverändertem Datenschema eine zukünftige Spielkorrektur voraussetzt, genügt eine höhere Mindestversion.
- **Künftige Erweiterungen** · Eine hypothetische zusätzliche Ligagröße könnte etwa Format 1.1 und Spiel 2.1.0 erfordern. Zuerst muss der neue Leser diese Regel tatsächlich unterstützen. Er muss die bisherigen Fälle weiter testen. Eine neue Hauptversion benötigt einen expliziten Leser oder eine Migration. Das reine Hochsetzen der Nummern erweitert die Liga-Engine nicht.

Die gemeinsame Prüfung liegt in `crates/bmp/src/package/compat.rs`. Für den nächsten Release die Version des Spiels und des Editors synchron halten. Die Standardwerte für Altarchive bleiben auf dem ersten unterstützten Stand. Vor Einführung der Versionsprüfung ausgelieferte Programme können die neuen Angaben ignorieren.

## Archivaufbau

Beispiel für ein reguläres Paket mit allen optionalen Medien. Beim manuellen Packen den **Inhalt** des Arbeitsordners auswählen. Die Datei `manifest.json` muss direkt auf der obersten Ebene liegen. ZIP mit Deflate oder unkomprimierten Einträgen verwenden. Die angegebenen Pfade sind einschließlich Großschreibung verbindlich. Als Trenner dient `/`. JSON als UTF-8 ohne BOM schreiben. Zahlen und boolesche Werte ohne Anführungszeichen speichern.

```text
testliga-26.bmpdata
├── manifest.json
├── competitions.json
├── clubs.json
├── squads.json
├── foreign.json
├── kits.json
├── coefficients.json
├── Wappen.zip
├── Stadien.zip                  optional
├── managers/                    optional, fortlaufend ab 05.webp
└── presentation/
    ├── pre-match.json
    ├── flag.svg                 falls flagSvg gesetzt ist
    ├── LICENSE-flag-icons.txt   je nach Quelle
    └── trophies/
        ├── league.webp
        ├── cup.webp
        ├── champions.webp
        ├── europa.webp
        └── conference.webp
```

Die inneren ZIPs bleiben als Dateien im äußeren ZIP. Gemeinsame HD-Grafiken, Sprachkataloge, Sounds, Szenen, Classic-Archive, Einstellungen und Spielstände liegen außerhalb. Das Format `bmp-assets/2` weiter unten beschreibt gemeinsam genutzte Medien und ist kein Ersatz für das Paketmanifest.

| Ebene | Versionsfeld | Stand im ausgelieferten Paket |
|---|---|---|
| Datenformat | manifest.json → dataFormatVersion | 1.0 |
| Spiel ab | manifest.json → minBmpVersion | 2.0.0 |
| Container | manifest.json → format / version | bmp-data / 2 |
| Ligen | competitions.json → formatVersion | 2 |
| Spielvorschau | presentation/pre-match.json → version | 2 |
| Wappenarchiv | Wappen.zip → info.json → format / version | bmp-crests / 1 |
| Stadionarchiv, falls vorhanden | Stadien.zip → info.json → format / version | bmp-stadiums / 2 |

Die Versionen werden unabhängig gelesen. Beim Ändern eines Vereins erhöht man keine dieser Nummern. Die Spielversion 2.0.0 gehört ebenfalls nicht in diese Felder.

## Die fünf mitgelieferten Vorlagen

Die Tabelle beschreibt die Dateien der Windows-Ausgabe 2.0.0. Die drei Abstiegszahlen stehen in Ligenreihenfolge. Ein Plus kennzeichnet zusätzliche Relegation zur nächsttieferen Liga.

| Datei | country / association | Größen | Pool | Direkter Abstieg | Besonderheit |
|---|---|---|---:|---|---|
| bundesliga-26-27.bmpdata | DE / GER | 18 / 18 / 20 | 8 | 2+ / 2+ / 4 | Stadionprofile und Zusatzporträts |
| england-2026.bmpdata | GB / ENG | 20 / 20 / 20 | 4 | 3 / 3 / 4 | Englische Flagge, FA Cup |
| frankreich-2026.bmpdata | FR / FRA | 18 / 18 / 18 | 10 | 2+ / 2+ / 3 | Beispiel für drei kleine Ligen |
| italien-2026.bmpdata | IT / ITA | 20 / 20 / 20 | 4 | 3 / 3 / 4 | Vorjahreswerte als Zahlenpaare |
| spanien-2026.bmpdata | ES / ESP | 20 / 20 / 20 | 4 | 3 / 3 / 4 | SVG mit Wappen und verschobenem Ligatitel |

Beim Start liest bmp2026.exe die Paketmanifeste. Die letzte aktive Auswahl aus settings.ini hat Vorrang. Ohne verfügbare Auswahl ist Bundesliga 26-27 voreingestellt. Neue Dateien erkennt das Spiel beim nächsten Start.

## Eintrag im Hauptmenü

Classic und HD zeigen name als Überschrift und darunter bis zu zwei Zeilen aus description. Je Zeile gelten maximal 28 Zeichen und 197 logische Pixel. Der Umbruch erfolgt nach Möglichkeit zwischen Wörtern. Zu lange Texte enden mit einem Punkt. Ligagrößen und Relegationsregeln bleiben in competitions.json hinterlegt.

Das optionale Objekt description in manifest.json enthält kurze einzeilige Texte. Beispiel

~~~json
"description": {
  "de": "Aus der League One in die Premier League.",
  "en": "Climb from League One to the Premier League.",
  "it": "Dalla League One alla Premier League."
}
~~~

Das Spiel wählt die Sprache der Oberfläche und ersatzweise en. Bei fehlendem Text bleibt die Zeile leer. Leere Texte und Steuerzeichen gelten als fehlend. Ein Klick lädt das Paket erst nach erfolgreicher Prüfung. Die Liste zeigt fünf Einträge gleichzeitig.

Das Datenpaket wird vor dem Karrierestart im Hauptmenü ausgewählt. Alle Manager einer Karriere spielen mit demselben Paket. Rechtsklick in der Vereinsauswahl führt zurück zur Paketliste. Vereine, Kader, Wappen, Wettbewerbsregeln und der Spielstandordner `saves/<id>` wechseln gemeinsam. Die Archive werden beim ersten Öffnen geprüft und bis zum Programmende im Speicher gehalten.

## Pakete deaktivieren

Lege neben `data/packages/italien-2026.bmpdata` eine leere Datei namens `italien-2026.disabled` an. Beim nächsten Start verschwindet das Paket aus der Auswahl. Zum Reaktivieren die Markierungsdatei entfernen. Archive und Spielstände bleiben unverändert.

Paketautoren können in `manifest.json` das optionale Feld `"enabled": false` setzen. Ohne dieses Feld gilt `true`. Eine Markierungsdatei hat Vorrang. Deaktivierte Pakete zählen weder für die Pfeile noch für die Startauswahl. Mindestens ein aktives Paket ist zum Spielen erforderlich. `poc-check` prüft auch deaktivierte Archive.

## Zusätzliche Managerporträts

Die gemeinsamen Plätze 1 bis 4 bleiben reserviert. HD verwendet die vier WebP-Dateien in `assets/HD/managers`, Classic die vier importierten Originalgesichter. Pakete können bis zu 26 weitere Porträts mitbringen. Beispiel für zwei zusätzliche Plätze in `manifest.json`

```json
{
  "enabled": true,
  "managerPortraits": ["managers/05.webp", "managers/06.webp"]
}
```

Die Pfade sind relativ zum ZIP-Stamm, fortlaufend von 05 bis höchstens 30. Jedes Bild muss quadratisch, statisch und deckend sein, mit 40 bis 621 Pixeln je Seite. Fehlt die Liste, gibt es nur die vier gemeinsamen Plätze. Porträtnummern werden im Spielstand gespeichert. Bereits vergebene Nummern daher bei Aktualisierungen beibehalten.

Der Paketbau mit `tools/build_dataset.py --portraits <ZIP-oder-Ordner>` benötigt Pillow mit WebP-Unterstützung. Dateien wie `05-Klopp.png` werden auf maximal 621 × 621 Pixel verkleinert und als WebP mit Qualität 92 gespeichert. Classic berechnet aus denselben Bildern einmal pro Paket 40 × 40 Pixel mit der reservierten VGA-Palette. Neue Classic-Importe enthalten ausschließlich die vier Originalporträts. Alte Importarchive bleiben lesbar, etwaige angehängte Mod-Gesichter werden ignoriert.

## Verzeichnisse

- data/texts enthält die englischen und italienischen PO-Kataloge. Deutsch ist die Quellsprache.
- Der Kontext `mod2026.report` enthält die Kurzberichte für Englisch und Italienisch. Die Platzhalter in geschweiften Klammern müssen unverändert bleiben. `match.image` enthält die Ereignisbeschriftungen. Das Programm lädt geänderte Kataloge beim Neustart. Die deutschen Berichte verwenden weiterhin die ursprüngliche Textauswahl.
- Zum Prüfen einer Sprache beispielsweise `bmp2026.exe --lang it poc-run mod2026` verwenden. Die Wahl im normalen Startmenü bleibt davon unberührt.
- data/packages enthält je Land und Saison eine ZIP-Datei mit der Endung .bmpdata.
- assets/HD enthält gemeinsame HD-Oberfläche und Managerbilder.
- assets/General enthält Stadiongeräusche und scenes.zip mit eigenen Szenen.
- assets/Classic/ enthält die lokalen Importarchive und wird erst beim Grafikimport angelegt.

## Import unter Windows

Bei der Startfrage kann man Nein wählen und direkt in HD spielen. Bei Ja im Originalordner BMMAIN.EXE, BMP.BAT oder BMP.EXE auswählen. Die Datei wird nicht ausgeführt. Eine zweite Frage bietet Vereine, Spieler und Wappen als eigenes Paket an. Keine Spielstände. Die bisherige Reihenfolge bleibt erhalten. Im Standardpaket rücken die letzten zwei Vereine der zweiten und dritten Liga je eine Stufe nach unten.

Tab wechselt nach dem Import die Ansicht. N wechselt im HD-Spiel die Szenendarstellung. settings.ini mit [Assets] szenen=Classic wählt die importierten Bewegungsdaten, ohne diese Einstellung gelten die eigenen Szenen.

## Vertrag für Datenpakete

Die Datei bundesliga-26-27.bmpdata dient als Vorlage. Die Bundesliga behält die ID mod2026. Der alte Name mod2026.bmpdata wird akzeptiert, wenn die neue Datei fehlt. Für alle anderen Pakete entspricht der Dateiname ohne Endung der ID in manifest.json. Die Felder format und version sind bmp-data und 2. Die Spielversion und die Formatversion sind unabhängig. Der Lader akzeptiert außerdem Archive des Formats 1 mit den bisherigen Vorgaben für Trikots, Verbände und Beschriftung. Bestehende Spielstände bleiben bei gleicher ID im bisherigen Verzeichnis. Für andere Vereinsidentitäten, Länder oder Zuordnungen eine neue ID verwenden. Slots und Länderindizes sind Bestandteil der Spielstände.

Die ID besteht aus 1 bis 40 Kleinbuchstaben, Ziffern und Bindestrichen. Der Anzeigename darf bis zu 64 Zeichen lang sein. Die folgenden Pfade sind fest. Die JSON-Dateien verwenden UTF-8. Die Archive werden im Speicher gelesen. Ein Archiv darf höchstens 2048 Einträge, 32 MiB pro Datei und insgesamt 96 MiB entpackte Daten enthalten. Doppelte Pfade sind unzulässig.

```json
{
  "format": "bmp-data", "version": 2, "source": "dataset",
  "dataFormatVersion": "1.0", "minBmpVersion": "2.0.0",
  "id": "mod2026", "name": "Bundesliga 26-27",
  "competitions": "competitions.json", "clubs": "clubs.json",
  "squads": "squads.json", "foreign": "foreign.json",
  "kits": "kits.json", "coefficients": "coefficients.json",
  "crests": "Wappen.zip", "stadiums": "Stadien.zip",
  "presentation": "presentation/pre-match.json"
}
```

| Datei | Inhalt |
| --- | --- |
| competitions.json | Land, Liganamen, Startplätze, Spieltage, Punkte, Aufstieg, Abstieg, Relegation, Pool und nationaler Pokal |
| clubs.json | 64 nationale Vereine in Slotreihenfolge samt Wappennummer und gegebenenfalls Stadionkapazität |
| squads.json | 64 Kader in derselben Reihenfolge mit je bis zu 20 Spielern |
| foreign.json | Internationale Vereine auf den Plätzen 64 bis 199 |
| kits.json | 200 Einträge in Slotreihenfolge. home und away enthalten shirt und shorts als sechs Hex-Ziffern ohne #, optional second |
| coefficients.json | 40 Verbände in Speicherreihenfolge, der eigene zuerst. Eindeutiger code aus drei Großbuchstaben, name und fünf Zahlen in seasons, älteste zuerst. Bereich 0 bis 31,875 |
| Wappen.zip | Vektorwappen und Bitmap-Ersatz im bisherigen Wappenformat |
| Stadien.zip | Optionale Stadionprofile und Finalstadien. Fehlt das Stadion eines Vereins, greift die generische Darstellung |
| presentation/pre-match.json | Flagge, Titelposition und RGB-Farben je Paket |
| presentation/flag.svg | Optionale Flagge, inklusive eingebetteter Pfade etwa für das spanische Wappen |
| presentation/trophies/*.webp | Fünf transparente Einzelbilder in Präsentationsformat 2 |
| presentation/trophies.webp | Nur im bisherigen Präsentationsformat 1. Das Sammelbild mit Quellrechtecken bleibt lesbar |

## Feldreferenz

Die Beispiele in diesem Abschnitt zeigen einzelne Datensätze. Dateien mit mehreren Datensätzen sind JSON-Arrays. Ein einzelner Verein allein ist kein ladbares Paket. Für die Vollständigkeit gelten die Anzahlen in der folgenden Tabelle.

### Welche Nummer gehört wohin?

Ein **Slot** ist die feste Nummer des Vereins in den Ausgangsdaten. Die Nummer beginnt bei 0. Der Tabellenplatz dagegen beginnt bei 1 und ändert sich während der Saison. Der Dateiname des Wappens folgt dem Slot, die historische Bildnummer in `clubs.json` hat zusätzlich einen Versatz von 80.

| Bezug | Erster nationaler Verein | Letzter nationaler Verein | Erster internationaler Verein |
|---|---:|---:|---:|
| slot | 0 | 63 | 64 |
| Index in clubs.json und squads.json | 0 | 63 | – |
| Index in foreign.json | – | – | 0 |
| Index in kits.json | 0 | 63 | 64 |
| crest in clubs.json | 80 | 143 | – |
| id in Wappen.zip | 0 | 63 | 64 |
| SVG-Datei im Wappenarchiv | clubs/000.svg | clubs/063.svg | clubs/064.svg |
| club_id in Stadien.zip | 0 | 63 | 64 |

**Beispiel für einen Vereinswechsel.** Beim Austausch der Vereine auf den Plätzen 0 und 18 die Vereins- und Kaderinhalte sowie die Trikots tauschen. Danach die Felder `slot`, `crest` und gegebenenfalls `league` an den Zielplatz anpassen. Auch die beiden Wappengrafiken, ihre Metadaten und die Stadionzuordnungen mitnehmen. Allein eine Namensänderung in `clubs.json` bewegt weder Kader noch Grafik. Bei veränderter Vereinsidentität immer eine neue Paket-ID verwenden. Die Prüfung des Ligaprofils erkennt keinen Tausch zweier Vereine bei gleicher Ligagröße.

### manifest.json

| Schlüssel | Typ | Regel für neue Pakete |
|---|---|---|
| dataFormatVersion | Text | `"1.0"` · [Kompatibilität](#datenformat-und-mindestversion) |
| minBmpVersion | Text | `"2.0.0"` · Mindestversion von BMP2026 |
| format, version | Text, Ganzzahl | `"bmp-data"`, `2` |
| source | Text | `dataset` für selbst erstellte Pakete. `classic` für den besonderen Importpfad mit strength.json und indizierten Wappen |
| id | Text | 1–40 Zeichen aus a–z, 0–9 und Bindestrich. `mod2026` und der Dateistamm `bundesliga-26-27` bezeichnen dieselbe Vorlage. |
| name | Text | 1–64 Zeichen, keine Steuerzeichen, kein reiner Leerraum. Kurze Titel verwenden, da die Menüzeile schmaler ist. |
| enabled | Wahrheitswert, optional | Ohne Eintrag aktiv. `false` sperrt das Paket. Der Text `"false"` ist kein Wahrheitswert. |
| description | Objekt, optional | Schlüssel de, en und it. Pro Sprache ein kurzer Text. Ersatzsprache Englisch. |
| competitions, clubs, squads, foreign, kits, coefficients, presentation | Text je Schlüssel | Die festen Pfade im [Manifestbeispiel](#vertrag-für-datenpakete) übernehmen. Sie sind nicht frei umbenennbar. |
| crests | Text | `Wappen.zip` für dataset, `crests/` für classic |
| stadiums | Text oder null | `Stadien.zip` bei vorhandenem Archiv. Sonst null oder weglassen und auch das Archiv entfernen. |
| managerPortraits | Liste von Pfaden, optional | [Zusätzliche Porträts](#zusätzliche-managerporträts) ab 05 in aufsteigender Reihenfolge |

Das Startmenü liest nur Manifeste bis einschließlich 65.536 Byte. Ein korrektes Manifest allein garantiert nicht, dass die zugehörigen Ressourcen geladen werden können.

### clubs.json · 64 nationale Mannschaften

```json
{
  "slot": 0, "name": "FC TESTSTADT", "crest": 80,
  "stadium": {"name": "Sportpark", "capacity": 28000},
  "previousTable": {
    "wins": 15, "draws": 9, "losses": 10,
    "goals_for": 54, "goals_against": 41, "rank": 6
  }
}
```

- `slot`, `name`, `crest` und die Vorjahresdaten angeben. Der nationale Name belegt maximal 22 Byte in CP437. Der JSON-Text selbst bleibt UTF-8. Nicht darstellbare Zeichen vermeiden.
- In Wettbewerbsformat 2 ergibt sich die Liga aus der Reihenfolge. Ein vorhandenes Feld `league` muss exakt zur Liga- oder Pool-ID passen. `table_league` kann die frühere Liga beschreiben und bestimmt keine aktuelle Zugehörigkeit.
- Für neue Pakete `previousTable` verwenden. Die Werte sind ganze Zahlen. Tore, Gegentore und Rang sowie die intern gebildeten Werte `2 × wins + draws` und `2 × losses + draws` müssen jeweils zwischen 0 und 255 liegen. Diese historische Darstellung dient der Stärkeberechnung. Für die laufende Tabelle gilt die Drei-Punkte-Regel.
- Alternative für bestehende Pakete wie Italien sind `previousPoints` und `previousGoals` mit jeweils zwei Zahlen sowie `previousRank`. Ist `previousPoints` gesetzt, haben diese drei Felder Vorrang. Die Varianten nicht mischen.
- `stadium.capacity` ist die optionale Kapazität als positive Ganzzahl. Sie ist unabhängig von der grafischen Zuordnung in Stadien.zip. Redaktionelle Angaben wie `sources`, `source` und `fetched` bei der Weitergabe erhalten.

### squads.json · 64 Kader

```json
{
  "slot": 0, "club": "FC TESTSTADT",
  "players": [
    {"name": "MEIER", "position": "TW", "market_value_eur": 1500000,
     "birth_date": "2001-08-23", "foot": "R"},
    {"name": "KLEIN", "position": "AB", "age": 25, "foot": "L+R"}
  ]
}
```

| Schlüssel | Bedeutung |
|---|---|
| slot, players | Slot wie im Vereinsarray. Bis zu 20 Spieler je Kader. Für vollständige Mannschaften alle 20 Plätze belegen. |
| club | Lesbarer Kontrollname. Die Zuordnung erfolgt nach Slot. |
| name | Name des Spielers mit maximal 25 Byte in CP437. Die Reihenfolge der Spieler ist relevant für die Namensplätze bei Ereignissen. |
| position | Redaktionelle Angabe wie TW, AB, MF oder ST. Das Feld sortiert die Spieler nicht automatisch. Die Reihenfolge der Vorlage übernehmen. |
| market_value_eur | Optionaler Marktwert in ganzen Euro ohne Währungszeichen. Das Spiel leitet daraus einen Stärkewert ab. |
| age, birth_date | Optionales festes Alter von 15 bis 55 hat Vorrang. Sonst dient das Geburtsdatum im Format JJJJ-MM-TT zur Altersberechnung am 1. Juli des Startjahrs aus `competitions.json`. |
| foot | Optional `L`, `R` oder `L+R`. Für die automatische Vorgabe das Feld weglassen. |

### foreign.json · 136 internationale Mannschaften

```json
{"slot": 64, "name": "CITY FC", "country": "ENG", "competition": "CL", "strength": 85}
```

Das Beispiel gilt für ein deutsches Paket. Bei Index 0 beginnt Slot 64. `name` darf maximal 19 CP437-Byte belegen. `country` muss auf einen der 39 **ausländischen** Verbände verweisen. `competition` folgt den Slotbereichen CL 64–108, EL 109–153 und UCOL 154–199. `strength` ist eine Ganzzahl, für reguläre Teams im Bereich 0–99 halten. Der Lader übernimmt diesen Wert für alle drei Stärkekomponenten. Ein eingetragener Kaderwert allein ersetzt `strength` nicht.

### coefficients.json · 40 Verbände

```json
{"code": "GER", "name": "DEUTSCHLAND", "seasons": [16.214, 17.125, 19.357, 18.421, 21.785]}
```

- Der eigene Verband steht an Index 0 und entspricht `competitions.association`. `code` besteht aus drei eindeutigen Großbuchstaben A–Z. Der Name hat höchstens 20 Zeichen.
- `seasons` enthält genau fünf Zahlen von 0 bis 31,875, älteste zuerst. Im JSON Dezimalpunkte verwenden. Das Spiel rundet intern auf Achtelpunkte. Die Reihenfolge der Verbände ist nicht die aktuelle Rangfolge.
- Beim Länderwechsel den eigenen Verband an die erste Stelle bringen und die Länder aller ausländischen Vereine prüfen. Beispiel England verwendet `country: "GB"` im Wettbewerbsprofil und `association: "ENG"`. Ein ausländischer Verein darf in diesem Paket nicht ebenfalls ENG tragen.

### kits.json · 200 Trikotpaare

```json
{
  "slot": 0,
  "home": {"shirt": "174CA6", "shorts": "FFFFFF", "second": "FCDB31"},
  "away": {"shirt": "FFFFFF", "shorts": "174CA6"}
}
```

Für jeden Slot beide Ausrüstungen angeben. `shirt` und `shorts` sind Pflicht, `second` ist optional. Jede Farbe besteht aus sechs Hex-Ziffern in der Reihenfolge Rot, Grün, Blau ohne führendes #. In der Spielvorschau werden Farben dagegen als drei Zahlen geschrieben.

### Wappen.zip und Stadien.zip

`Wappen.zip` enthält im Stamm eine `info.json`. Das Beispiel zeigt den ersten Eintrag in gekürzter Form.

```json
{"format":"bmp-crests","version":1,"clubs":[{"id":0,"file":"clubs/000.svg"}]}
```

Für das echte Archiv sind 200 eindeutige IDs von 0 bis 199 erforderlich. Jede ID verweist auf `clubs/NNN.svg` oder `clubs/NNN.png` mit dreistelliger Nummer. PNG ist die Alternative bei fehlender SVG. Beim Formatwechsel auch den Eintrag in info.json ändern. Maximal 512 ZIP-Einträge, 2 MiB pro gelesener Datei, 32 MiB insgesamt für die Wappendaten. Die vollständige Ladeprüfung versucht, alle Wappen zu rendern.

`Stadien.zip` enthält eine eigene `info.json` mit `format: "bmp-stadiums"` und `version: 2`. Der Eintrag `{"club_id":0,"venue_id":"sportpark","reference_capacity":28000,"unlock_capacity":54000}` verweist auf `venues/sportpark.json`. Für die ID sind 1–48 Zeichen aus a–z, 0–9 und Bindestrich erlaubt. Mehrere Vereine dürfen ein Profil teilen. Die Finalkennungen heißen `dfb`, `champions`, `europa` und `conference`. Ein fehlendes Vereinsprofil erlaubt das generische Stadion. Ein beschädigtes, im Manifest angekündigtes Archiv kann dagegen den Paketstart verhindern. [Details zum Stadionformat](Stadionformat.md)

### Spielvorschau und Trophäen

Die Versionsnummer in `presentation/pre-match.json` gilt unabhängig vom Paketformat. So sieht die spanische Konfiguration aus.

```json
{
  "version": 2,
  "flagSvg": "presentation/flag.svg",
  "flagExtendEdges": true,
  "leagueTitleOffsetY": 90,
  "stripes": [[170,21,27],[241,191,0],[170,21,27]],
  "leagueBackground": [48,17,39],
  "leagueGlow": [217,138,34],
  "leagueAccent": [255,189,72],
  "cupBackground": [38,11,50],
  "cupGlow": [161,27,87],
  "cupAccent": [255,209,87]
}
```

- `leagueTitleOffsetY` verschiebt den Titel der Flaggenansicht (Liga und Relegation) in Classic und HD. Die Mitte liegt bei Y = 120. Erlaubt sind ganze Zahlen von -100 bis +100 in logischen Pixeln. Positive Werte gehen nach unten. Ohne Angabe gilt 0. Bei +90 liegt die Textmitte auf Y = 210, auch in 16:9.
- `flagExtendEdges` steuert die Breite im HD-Modus. Bei `true` bleibt die 4:3-Grafik mittig erhalten und die äußersten Farbspalten werden bis zum Rand fortgesetzt (Spanien und England). Bei `false` oder ohne Angabe füllt die SVG die gesamte Breite proportional nach Streifenanteilen (Italien und Frankreich).
- Ohne `flagSvg` verwendet HD die drei waagerechten `stripes`. Bei Angabe muss `presentation/flag.svg` vorhanden sein. Bis 512 KiB, unkomprimierter SVG-Inhalt mit eigenem viewBox, keine externen Bilder. Classic nutzt die Spielpalette. Spaniens Vorlage stammt aus [flag-icons](https://github.com/lipis/flag-icons/blob/main/flags/4x3/es.svg). Der Lizenztext liegt in `presentation/LICENSE-flag-icons.txt`.
- Alle Farbkanäle liegen zwischen 0 und 255. `Background` färbt den Hintergrund und das Textfeld, `Glow` den Lichtschein und `Accent` die Zierlinien der HD-Siegerkarte. `league` und `cup` gelten getrennt. Liga-Hintergrund und Licht sind optional.
- Format 2 verwendet unter `presentation/trophies/` die Dateien `league.webp`, `cup.webp`, `champions.webp`, `conference.webp` und `europa.webp`. Jeweils ein statisches WebP mit Alphakanal, quadratisch oder hochkant, maximal 2048 Pixel hoch. Motiv knapp freistellen. Zum Austauschen nur die jeweilige Datei ersetzen. Classic verkleinert die Bilder auf die ursprüngliche Größe. Format 1 behält `atlas` und `trophies` mit Rechtecken [x, y, Breite, Höhe].
- Beim Paketbau mit `tools/build_dataset.py` kommt `pre-match.json` aus dem Datenverzeichnis. Die Bilder und Lizenzdateien stehen unter `presentation/` im Grafikverzeichnis. Der Editor bietet die Einzelbilder und die Flagge unter Grafik an.

### Ligazusammenstellung

Das Paket **Bundesliga 26-27** behält die ID `mod2026`. Im ZIP-Archiv `data/packages/bundesliga-26-27.bmpdata` enthält `competitions.json` die Regeln. Die Datei verwendet `formatVersion` 2. Die drei Einträge in `leagues` stehen in der Reihenfolge von der höchsten zur niedrigsten Liga.

| Feld je Liga | Bedeutung |
|---|---|
| `teamCount` | 18 oder 20 Mannschaften, entsprechend 34 oder 38 Spieltage |
| `directRelegation` | 0 bis 4 direkte Absteiger am Tabellenende. Genau so viele Spitzenplätze der nächsttieferen Liga steigen direkt auf. |
| `relegationPlayoff` | `true` für Hin- und Rückspiel, `false` für keinen weiteren Wechsel. In Liga 3 immer `false`, da der Pool keine Tabelle hat. |

Beispiel für die erste Liga mit 20 Vereinen, drei direkten Absteigern und zusätzlicher Relegation. Die Plätze 18–20 steigen ab, die Plätze 1–3 der zweiten Liga steigen auf. Platz 17 spielt gegen Platz 4.

```json
{
  "id": "bundesliga", "name": "Bundesliga", "shortName": "BUNDESLIGA",
  "icon": "BUNDESL.", "tier": 1, "teamCount": 20,
  "directRelegation": 3, "relegationPlayoff": true
}
```

Bei `formatVersion: 2` kann man die berechneten Felder `firstSlot`, `matchdays`, `directPromotion` und `playoffs` weglassen. Dasselbe gilt für `firstSlot`, `teamCount` und `directPromotion` im Objekt `pool`. Wer sie mitliefert, muss sie bei Regeländerungen konsistent halten. Für 18/18/20 beginnen die Ligen bei Slot 0, 18 und 36 und der Pool bei 56. Für 20/20/20 sind es 0, 20, 40 und 60.

Der Spielplan, die Aufstiegsplätze, die Relegationspaarungen und der Pool folgen automatisch. Der nationale Pokal nutzt weiterhin alle 64 Vereine. Die ersten Slots belegen die Vereine der ersten Liga, direkt danach folgen Liga 2 und 3. Die übrigen 4 bis 10 Vereine bilden den Pool. Für den Aufstieg aus dem Pool gilt weiterhin das Renommee. Lizenzentzug und der Neustart nach dem Abstieg aus Liga 3 bleiben Sonderfälle.

Die Reihenfolge der Vereine, Kader, Wappen und Trikots bleibt bei einer Größenänderung erhalten. Der Paketgenerator lässt die abgeleiteten Liga-IDs aus der gepackten Vereinstabelle weg. Vorhandene explizite Liga-IDs müssen zu den Slotbereichen passen. Ältere Wettbewerbsdateien mit `formatVersion` 1 bleiben lesbar.

Für eine Variante mit eigenen Karrieren die Datei kopieren und den Dateinamen, `manifest.json` → `id` und `name` anpassen. Nach dem ersten Spielstart steht die Zuordnung unter `saves/<id>/Ligaprofil.json`. Sobald MAN-Spielstände vorhanden sind, schützt der Lader die Karriere gegen veränderte Regeln unter derselben ID. Ältere Karrieren ohne Zuordnung gelten als Standardprofil. Eine reine Namensänderung bleibt möglich.

### Wechsel der Liga und Darstellung

In competitions.json bezeichnet country das Land mit zwei Großbuchstaben und association den ersten Eintrag der Verbandsliste mit drei Großbuchstaben. Die Wettbewerbsstruktur wird gegen ruleset mod2026 geprüft. `startYear` ist das ganzzahlige Startjahr der ersten modernen Saison von 2026 bis einschließlich 2099. Der historische Start bleibt bei 1963. Die ursprünglichen Pakete verwenden 2026. Für jede Folgesaison eine neue Paket-ID vergeben. Im Feld `table_league` steht nach dem Saisonwechsel die bisherige Liga. Die neue Liga folgt aus der Position in der Slotfolge. Die drei Ligen und nationalCup verwenden name für Überschriften (bis 18 Zeichen), shortName für schmale Flächen (bis 10) und icon für maximal zwei Zeilen mit je neun Zeichen. Für die erste Liga und den Pokal kann victory die drei kurzen Texte für den Titeljubel enthalten. Fehlen diese, gilt shortName. Vereins- und Wettbewerbsnamen müssen mit der BMP-Schrift darstellbar sein. Bei Wettbewerbsnamen führende und abschließende Leerzeichen sowie die reservierten Zeichen `[]{}|~^` vermeiden. Für die Jubeltexte unter `victory` je Sprache (`de`, `en`, `it`) höchstens 26 druckbare ASCII-Zeichen verwenden.

```json
{
  "name": "Coppa Italia", "shortName": "COPPA", "icon": "COPPA\nITALIA",
  "victory": {"de":"POKALSIEGER","en":"CUP WINNERS","it":"COPPA ITALIA VINTA"},
  "teamCount": 64, "includePool": true
}
```

clubs.json verwendet previousTable mit wins, draws, losses, goals_for, goals_against und rank. Der Generator übernimmt das bisherige saisonbezogene Feld automatisch. Die Wappennummer ist 80 plus Slot. squads.json folgt den Slots 0 bis 63. Das Spiel verwendet die Vereinsidentität auch nach einem Auf- oder Abstieg. Die Reihenfolge der 200 Trikotzeilen muss mit den Vereinsidentitäten übereinstimmen. Farbfelder verwenden beispielsweise "012345" für RGB 1, 35, 69. Die internationalen Slots 64–108 verwenden CL, 109–153 EL und 154–199 UCOL. country referenziert den dreistelligen Verbandscode. Ausländische Namen dürfen höchstens 19 Zeichen verwenden, weil der Spielstand den Rest des Feldes für die Wertung benötigt.

Wappen.zip enthält 200 Einträge im Format bmp-crests/1. HD, die niedrig aufgelöste Bildfläche und die Classic-Darstellung greifen auf dieselben Wappen zu. Für ein Land ohne eigene Stadionprofile die Datei Stadien.zip weglassen und stadiums im Manifest auf null setzen. Die Vereinsprofile sind optional. Ein fehlendes Einzelprofil führt zum generischen Stadion.

### Classic-Import

Beim Import dient das Paket mit der ID `mod2026` als Vorlage. Fehlt es, wird das zuletzt gewählte reguläre Paket oder das erste verfügbare reguläre Paket verwendet. Die Zuordnung zu Verbänden, Europapokalen und Trikots wird nach Slot aus der Vorlage übernommen. Die DOS-Dateien enthalten diese modernen Zuordnungen nicht. Beim Import entsteht eine eigene ID aus der Prüfsumme der Vereinsdaten und Wappen. Anstelle von Wappen.zip und Stadien.zip nutzt das Importpaket die nummerierten Wappen unter crests/ und generische Stadien. strength.json bewahrt die drei ursprünglichen Stärkewerte pro Verein. Der Import erstellt keine künstlichen Geburtsdaten oder Marktwerte. Neue Vereinsimporte speichern die Wappen als indizierte PNGs unter crests/. Alte VGA-Wappen bleiben lesbar. Das Programm führt keine Datei aus dem Archiv aus.

## Grenzen des Prototyps

Das Standardpaket verwendet 18, 18 und 20 Vereine sowie acht Vereine im Pool. Die Drei-Punkte-Regel, die Startsaison, das slotbezogene Ausgangsrenommee, die Anzahl der Verbände, die Startplatzbereiche der Europapokale und die europäischen Wettbewerbstypen bleiben an das bestehende Profil gebunden. Der Produktname, historische Inhalte und einzelne redaktionelle Texte bleiben erhalten. Die Paketauswahl erfolgt im Hauptmenü vor der Karriere. Die Umschaltung zwischen Ländern innerhalb einer Karriere ist nicht vorgesehen. Das eigenständige Intro nutzt die HD-Grafik. Die DOS-Titelmusik und DIGI.VOC sind nicht enthalten. Die Szenenfamilien E und J nutzen zunächst Varianten von Alleingang und Torwartfehler. Der Classic-Import erwartet die DOS-Installation mit BMMAIN.EXE und PIC. Ein bereits konvertierter Port ohne Originaldaten genügt nicht.

## Ein Datenpaket ohne Rust-Build erstellen

Die Verzeichnisse docs/mod2026/data und HD dienen als Vorlagen. Das Grafikverzeichnis benötigt Wappen.zip, optional Stadien.zip und je nach Präsentationsformat interface/trophies.webp oder presentation/trophies/. Das Werkzeug schreibt ausschließlich neue Dateien. Für eine neue Variante die Daten in einer Arbeitskopie bearbeiten und einen eigenen Dateinamen wählen.

```powershell
python tools/build_dataset.py Daten Grafik Ausgabe/data/packages/testliga.bmpdata --name "Testliga" --check Ausgabe/bmp2026.exe
python tools/test_dataset.py Ausgabe/bmp2026.exe Ausgabe/data/packages/bundesliga-26-27.bmpdata
```

poc-check prüft die Ressourcen einschließlich der Wappen und gibt bei Format 2 ein JSON mit den tatsächlich geladenen Liga- und Pokalnamen, Verbandsnamen, der ersten Trikotfarbe und dem Stadionstatus zurück. Es legt keine Spielstände an. test_dataset.py verwendet die Mod-2026-Ausgangsdaten als Testvorlage und erzeugt temporär eine abweichende Liga und absichtlich ungültige Archive.

## Paket prüfen

In PowerShell im entpackten Spielordner ausführen. Für die Kopie aus dem ersten Abschnitt lautet die Paket-ID `testliga-26`. Für die mitgelieferte Bundesliga lautet sie `mod2026`, obwohl die Datei anders heißt.

```powershell
.\bmp2026.exe poc-check testliga-26 | Out-Host
if ($LASTEXITCODE -ne 0) { throw "Paketprüfung fehlgeschlagen" }
```

Der Befehl erwartet die **ID ohne Dateiendung**. Er lädt die Paketdaten und die Ressourcen der Installation. Auch deaktivierte Pakete lassen sich so prüfen. Bei Erfolg liefert das Programm JSON und Exitcode 0. Es legt dabei keinen Spielstand an.

| Ausgabe | Was kontrollieren? |
|---|---|
| `dataFormatVersion`, `minBmpVersion` | Datenvertrag und erforderliche Spielversion |
| `id`, `format` | Richtige Kopie und Formatversion |
| `leagues`, `cup`, `association` | Geladene Namen der drei Ligen, des Pokals und des Verbands |
| `teams`, `rounds` | Mannschaften und Spieltage je Liga |
| `directRelegation`, `playoffs` | Direkte Absteiger und Relegation je Liga |
| `shirt0` | RGB-Werte des ersten Heimtrikots in Dezimalschreibweise |
| `portraitCount`, `stadiums` | Gesamtzahl der Porträts und Vorhandensein des Stadionarchivs |

Eine erfolgreiche Prüfung erkennt zum Beispiel kein vertauschtes Paar gültiger Wappen. Vor der Weitergabe eine neue Testkarriere starten, den ersten und letzten Verein jeder Liga kontrollieren, Heim- und Auswärtstrikots vergleichen und die Liga- und Pokalvorschau in beiden Bildformaten öffnen. Danach speichern und erneut laden. Bei geänderten Aufstiegsregeln auch einen Saisonwechsel testen.

## Fehlersuche

| Symptom | Prüfung und Abhilfe |
|---|---|
| Paket fehlt im Hauptmenü | Dateiendung und Ablageort kontrollieren. `manifest.json` direkt im ZIP-Stamm ablegen, maximal 65.536 Bytes. Aktivierung, Markierungsdateien und doppelte IDs prüfen. |
| Paket sichtbar, Laden schlägt fehl | Das Menü liest zunächst das Manifest. Mit `poc-check` die vollständigen Dateien prüfen. Pfade mit Großschreibung, JSON-Typen und Anzahl der Einträge vergleichen. |
| Auch die unveränderte Bundesliga scheitert | Mit `poc-check mod2026` die Basisinstallation prüfen. EXE, SDL2, gemeinsame Assets und Sprachdateien zusammen im entpackten Spielordner belassen. |
| Falscher Kader, Trikot oder Wappen | Den gleichen Slot in allen Listen und die ID im Wappenarchiv vergleichen. Der Vereinsname dient nicht als Schlüssel. |
| Ligaprofil passt nicht zum Spielstand | Bestehende Karrieren samt `Ligaprofil.json` sichern. Für geänderte Ligagrößen oder Aufstiegsregeln eine neue Paket-ID verwenden. Die Schutzdatei bestehender Spielstände erhalten. |
| Generisches Stadion trotz Archiv | Vereinszuordnung, Stadionoption und Freischaltkapazität im Stadionprofil prüfen. `stadiums: true` bestätigt nur das Archiv. |

Für reproduzierbare Fehlermeldungen die Paket-ID, Spielversion, Änderung gegenüber der Vorlage, Ausgabe von `poc-check` und den betroffenen Slot angeben. Persönliche Spielstände gehören nicht ins Datenpaket.

## Bauen und prüfen

Im Repository unter Windows mit der bisherigen SDL2-Buildumgebung ausführen. Der Zielordner muss neu sein. Standardmäßig werden die fertigen Pakete übernommen. Zum Neubau der Bundesliga kann vor SDL noch Portraets angegeben werden. Portraets ist ein ZIP oder ein Ordner mit den 26 nummerierten PNG-Dateien. SDL enthält die Windows-Bibliothek und deren Lizenz.

```powershell
cargo build --locked --release -p bmp --bin bmp --features windows-portable
cargo build --locked --release --manifest-path tools/editor/Cargo.toml
python tools/package_poc.py target/release/bmp.exe Ausgabe SDL
Ausgabe/bmp2026.exe poc-check mod2026
Ausgabe/bmp2026.exe --import-classic D:/BMP/BMMAIN.EXE --clubs
Ausgabe/bmp2026.exe poc-run mod2026 --script tests/mod2026/playthrough_one_year.port.txt --shots QA --time 45817 --time2 45841
```

Ohne Schalter werden Grafiken, Schriften und verfügbare Szenen importiert. --clubs ergänzt die Vereinsdaten. --clubs-only importiert ausschließlich die Vereinsdaten und Wappen. Der Import überschreibt keine Archive. Der alte Startpfad mit data/MOD2026.DAT bleibt für bestehende Installationen erhalten.

## Classic-Import aus CMD und PowerShell

Der Import läuft direkt über `bmp2026.exe --import-classic`. Ohne Argumente öffnet sich das Spiel. Die Quelle ist ein Originalordner, ein Installationsordner mit Unterordner `data` oder der Pfad zur vorhandenen Original-EXE. Die Quelldatei wird nicht ausgeführt. Absolute und relative Pfade sind möglich. Die Ausgabe landet im Spielordner neben der EXE. Das Spiel vor dem Import schließen.

```powershell
.\bmp2026.exe --import-classic "D:\Spiele\BMP"
.\bmp2026.exe --import-classic "D:\Spiele\BMP\BMMAIN.EXE" --clubs
.\bmp2026.exe --import-classic "D:\Spiele\BMP" --clubs-only
.\bmp2026.exe --import-classic "D:\Spiele\BMP" --classic-scenes
```

Ein Beispiel pro Variante. Der einfache Aufruf legt das Classic-Archiv an und aktiviert es für Tab. `--clubs` erstellt zusätzlich ein eigenes Datenpaket mit Vereinen, Spielern und Wappen. `--clubs-only` lässt die Classic-Auswahl unverändert. `--classic-scenes` aktiviert die importierten Torszenen und ist auch zusammen mit `--clubs` möglich. Ohne diesen Schalter bleibt die Szenenauswahl unverändert. Spielstände werden nicht importiert.

Auf Erfolg folgt eine JSON-Zeile mit den Zielpfaden `classic` und `package` (jeweils `null` falls nicht angefordert) und `classicScenesRequested`. Bei einem Fehler erscheint eine Diagnose auf stderr. Rückgabecode 0 bedeutet Erfolg, 2 einen Fehler. Für PowerShell das Kommando mit `| Out-Host` abschließen und danach `$LASTEXITCODE` lesen. In CMD mit `start "" /wait bmp2026.exe --import-classic "D:/Spiele/BMP"` auf das Ende warten und dann `%ERRORLEVEL%` prüfen.

## Classic verwalten

Im Spielordner `BMP2026Eddi.exe --classic` starten oder im Editor links Classic wählen. Die Paketliste wird nach einem Import aktualisiert. Der Editor verwendet die Importprogramme aus seinem eigenen Installationsordner. Die bisherige Verwaltung ist ebenfalls verfügbar.

Spiel schließen und unter Windows `Classic verwalten.cmd` neben bmp2026.exe starten. Der Dialog verwendet Windows PowerShell und Windows Forms. Grafiken und Vereinsdaten können getrennt oder gemeinsam importiert werden. Ein Archiv lässt sich prüfen, aktivieren oder konvertieren. „Nur HD verwenden“ schaltet Classic ab. Die Auswahl der Szenendaten bleibt separat gespeichert. Ohne passende Classic-Daten werden die HD-Szenen verwendet. Die Änderungen gelten beim nächsten Spielstart.

`settings.ini` unter [Assets] classic enthält den Dateinamen oder `off`. Ohne Auswahl wird ein vorhandenes `classic.zip` aus dem ersten POC verwendet. „Konvertieren“ aktiviert das neu erzeugte Archiv und lässt die Quelle stehen. Der Import verwendet `classic-<crc32>.zip` mit der Prüfsumme des Manifests. Identische Daten werden wiederverwendet. Bei abweichendem oder beschädigtem Inhalt wird eine freie Endung von -1 bis -99 gewählt. Zum Entfernen erst deaktivieren oder ein anderes Archiv auswählen und dann das gewünschte ZIP aus assets/Classic verschieben. Datenpakete und Spielstände bleiben davon unabhängig.

## Grafikformat bmp-assets/2

HD verwendet den offenen Ordner assets/HD, Classic jeweils ein ZIP. Beide haben eine manifest.json auf oberster Ebene. Das Feld format ist bmp-assets, version ist die Zahl 2, mode ist HD oder Classic. files ordnet jedem relativen Nutzdateipfad die Dateilänge bytes und crc32 als achtstellige Hexzeichenfolge zu. Das Manifest selbst wird ausgelassen. Die Prüfsummen dienen zur Erkennung von Dateifehlern und belegen keine Herkunft.

- HD behält WebP, SVG und PNG. Das Verzeichnis wird beim Paketbau indiziert. Paketgebundene Wappen, Stadien und Pokale bleiben beim Datenpaket.
- Classic verwendet indizierte 8-Bit-PNGs mit unveränderten Palettenindizes. Die drei Paletten in palettes.json bestehen jeweils aus 256 RGB-Tripeln. Beim Bearbeiten keine gleichfarbigen Einträge zusammenlegen oder umsortieren.
- Unter fonts/ liegen pro Schrift ein PNG-Streifen mit 95 Feldern zu 32 Pixeln Breite und eine JSON-Datei mit widths und descent. Die Maske verwendet nur die Indizes 0 und 1.
- scenes/ enthält die optionalen Szenendaten im bestehenden Spielformat. Das alte bmp-classic/1 bleibt lesbar. Der Adapter rekonstruiert die bisherigen Bild- und Schriftdaten im Speicher und vergleicht sie beim Import mit der Quelle.

### Befehle im Spielordner

```text
bmp2026.exe poc-assets list
bmp2026.exe poc-assets check classic.zip
bmp2026.exe poc-assets upgrade classic.zip
bmp2026.exe poc-assets use classic.zip
bmp2026.exe poc-assets classic-scenes
bmp2026.exe poc-assets hd-scenes
bmp2026.exe poc-assets disable
bmp2026.exe poc-assets hd-check
```

Den Archivnamen bei Bedarf durch einen Namen aus list ersetzen. hd-check vergleicht die HD-Dateien mit dem ausgelieferten Index. Nur beim Paketbau erzeugt `bmp2026.exe poc-assets hd-index` einen neuen Referenzindex.

## Sprache und Übersetzungen

Über die drei Sprachschaltflächen in `Classic verwalten.cmd` lässt sich die Sprache ohne Classic-Import ändern. Der Dialog speichert de, en oder it in `settings.ini unter [Start] sprache`. Die Einstellung gilt für alle Datenpakete ab dem nächsten Spielstart. Nachrichten in bestehenden Spielständen behalten ihren Text.

Deutsch ist die Ausgangssprache im Programm. `data/texts/en.po` und `data/texts/it.po` ersetzen einzelne Einträge der eingebauten Übersetzungen. Eigennamen von Vereinen, Wettbewerben, Sponsoren und Trainingslagern bleiben erhalten. Die Zeitung verwendet pro Spielsituation eigene englische und italienische Formulierungen. Die Auswahl der deutschen Varianten läuft unverändert weiter. Importierte Bilder bleiben auf der Festplatte unverändert.

# BMP 2.0 · Datenpaket-POC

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

Der Spielplan, die Aufstiegsplätze, die Relegationspaarungen und der Pool folgen automatisch. Der nationale Pokal nutzt weiterhin alle 64 Vereine. Die ersten Slots belegen die Vereine der ersten Liga, direkt danach folgen Liga 2 und 3. Die übrigen 4 bis 10 Vereine bilden den Pool. Für den Aufstieg aus dem Pool gilt weiterhin das Renommee. Lizenzentzug und der Neustart nach dem Abstieg aus Liga 3 bleiben Sonderfälle.

Die Reihenfolge der Vereine, Kader, Wappen und Trikots bleibt bei einer Größenänderung erhalten. Der Paketgenerator lässt die abgeleiteten Liga-IDs aus der gepackten Vereinstabelle weg. Vorhandene explizite Liga-IDs müssen zu den Slotbereichen passen. Ältere Wettbewerbsdateien mit `formatVersion` 1 bleiben lesbar.

Für eine Variante mit eigenen Karrieren die Datei kopieren und den Dateinamen, `manifest.json` → `id` und `name` anpassen. Nach dem ersten Spielstart steht die Zuordnung unter `saves/<id>/Ligaprofil.json`. Sobald MAN-Spielstände vorhanden sind, schützt der Lader die Karriere gegen veränderte Regeln unter derselben ID. Ältere Karrieren ohne Zuordnung gelten als Standardprofil. Eine reine Namensänderung bleibt möglich.

### Wechsel der Liga und Darstellung

In competitions.json bezeichnet country das Land mit zwei Großbuchstaben und association den ersten Eintrag der Verbandsliste mit drei Großbuchstaben. Die Wettbewerbsstruktur wird gegen ruleset mod2026 geprüft. startYear muss 2026 sein. Die drei Ligen und nationalCup verwenden name für Überschriften (bis 18 Zeichen), shortName für schmale Flächen (bis 10) und icon für maximal zwei Zeilen mit je neun Zeichen. Für die erste Liga und den Pokal kann victory die drei kurzen Texte für den Titeljubel enthalten. Fehlen diese, gilt shortName. Vereins- und Wettbewerbsnamen müssen mit der BMP-Schrift darstellbar sein.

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

Das Standardpaket verwendet 18, 18 und 20 Vereine sowie acht Vereine im Pool. Die Drei-Punkte-Regel, die Startsaison, das slotbezogene Ausgangsrenommee, die Anzahl der Verbände, die Startplatzbereiche der Europapokale und die europäischen Wettbewerbstypen bleiben an das bestehende Profil gebunden. Der Produktname, historische Inhalte und einzelne redaktionelle Texte bleiben erhalten. Die Paketauswahl erfolgt als Dialog vor dem Spiel. Die Umschaltung zwischen Ländern innerhalb einer Karriere ist nicht vorgesehen. Das eigenständige Intro nutzt die HD-Grafik. Die DOS-Titelmusik und DIGI.VOC sind nicht enthalten. Die Szenenfamilien E und J nutzen zunächst Varianten von Alleingang und Torwartfehler. Der Classic-Import erwartet die DOS-Installation mit BMMAIN.EXE und PIC. Ein bereits konvertierter Port ohne Originaldaten genügt nicht.

## Ein Datenpaket ohne Rust-Build erstellen

Die Verzeichnisse docs/mod2026/data und HD dienen als Vorlagen. Das Grafikverzeichnis benötigt Wappen.zip, optional Stadien.zip und je nach Präsentationsformat interface/trophies.webp oder presentation/trophies/. Das Werkzeug schreibt ausschließlich neue Dateien. Für eine neue Variante die Daten in einer Arbeitskopie bearbeiten und einen eigenen Dateinamen wählen.

```powershell
python tools/build_dataset.py Daten Grafik Ausgabe/data/packages/testliga.bmpdata --name "Testliga" --check Ausgabe/bmp2026.exe
python tools/test_dataset.py Ausgabe/bmp2026.exe Ausgabe/data/packages/bundesliga-26-27.bmpdata
```

poc-check prüft die Ressourcen einschließlich der Wappen und gibt bei Format 2 ein JSON mit den tatsächlich geladenen Liga- und Pokalnamen, Verbandsnamen, der ersten Trikotfarbe und dem Stadionstatus zurück. Es legt keine Spielstände an. test_dataset.py verwendet die Mod-2026-Ausgangsdaten als Testvorlage und erzeugt temporär eine abweichende Liga und absichtlich ungültige Archive.

## Bauen und prüfen

Im Repository unter Windows mit der bisherigen SDL2-Buildumgebung ausführen. Der Zielordner muss neu sein. Portraets ist ein ZIP oder ein Ordner mit den 26 nummerierten PNG-Dateien. SDL enthält die Windows-Bibliothek und deren Lizenz.

```powershell
cargo build --locked --release -p bmp --bin bmp --features windows-portable
cargo build --locked --release --manifest-path tools/editor/Cargo.toml
python tools/package_poc.py target/release/bmp.exe Ausgabe Portraets SDL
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

## Sprache im POC

Über die drei Sprachschaltflächen in `Classic verwalten.cmd` lässt sich die Sprache ohne Classic-Import ändern. Der Dialog speichert de, en oder it in `settings.ini unter [Start] sprache`. Die Einstellung gilt für alle Datenpakete ab dem nächsten Spielstart. Nachrichten in bestehenden Spielständen behalten ihren Text.

Deutsch ist die Ausgangssprache im Programm. `data/texts/en.po` und `data/texts/it.po` ersetzen einzelne Einträge der eingebauten Übersetzungen. Eigennamen von Vereinen, Wettbewerben, Sponsoren und Trainingslagern bleiben erhalten. Die Zeitung verwendet pro Spielsituation eigene englische und italienische Formulierungen. Die Auswahl der deutschen Varianten läuft unverändert weiter. Importierte Bilder bleiben auf der Festplatte unverändert.

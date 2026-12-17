# Übergabe für den Merge von HD nach main

> **Erledigt am 17.12.2026.** Der Branch `HD` (Stand `fcf755d`) ist als Version 1.3.0 übernommen. Abweichend von dieser Übergabe startet das Spiel in Classic, nur das Titelbild ist immer HD, und der Auswahlbildschirm bietet beide Ansichten an ([PRD R49](docs/mod2026/PRD.md)). Der Text unten beschreibt den Stand der Übergabe. Das Ergebnis der Abnahme unter Linux steht [am Ende](#ergebnis-der-abnahme-unter-linux).

**Stand v1.2.0** · [Build und Tests](HD.md) · [Elf Bildvergleiche](docs/hd/README.md) · [Windows-Paket](tools/Build-HD.ps1)

Der Branch `HD` ergänzt Mod 2026 um eine optionale Darstellung. Beide Ansichten laufen in derselben Spielinstanz. Spielregeln, Eingabekoordinaten und Speicherformat sollen beim Merge unverändert bleiben.

> **Linux ist für die HD Edition ungetestet.** Weder der Build noch der Spielbetrieb unter Linux wurden für diesen Stand geprüft. Die Linux-Angaben in der [Projektanleitung](README.md#linux) beziehen sich auf den Basisport. Die bisherigen HD-Tests liefen unter Windows x64 mit Rust 1.91.1 und SDL 2.32.10.

## Auftrag für den übernehmenden Agenten

1. Prüfe die aktuellen Branch-Spitzen und ermittle, welche Änderungen seit v1.2.0 auf `main` hinzugekommen sind. Die Commit-IDs unten beschreiben den Übergabestand.
2. Integriere die optionale HD-Ansicht in den aktuellen Port. Erhalte den bisherigen CLI-Einstieg, die Classic-Ausgabe ohne installiertes HD-Paket und die gemeinsame Spiellogik. Behandle den Windows-Direktstart separat.
3. Prüfe den zusammengeführten Stand anhand der [Abnahme](#abnahme-vor-dem-merge). Dokumentiere pro Plattform den getesteten Commit, die Befehle, die Ergebnisse und die offenen Prüfungen. Weise im PR ausdrücklich auf fehlende Linux-Tests hin, solange sie ausstehen.
4. Halte den Umfang auf die Integration beschränkt. Änderungen am Szenenlabor, neue Designs und die Veröffentlichung fertiger Spielpakete sind eigenständige Aufgaben.

## Ausgangspunkt und Richtung

`3850def` führt den bisherigen HD-Stand `cf81434` mit v1.2.0 aus `main` (`98bc1df`) zusammen. Die Anpassungen an Zeitung und Stadion stecken bereits in diesem Merge-Commit. Übernimm den **gesamten aktuellen HD-Zweig** einschließlich der späteren Pixel-HD-Integration und Dokumentation. Ein Cherry-Pick des letzten Commits allein würde den Code auslassen.

Die folgenden Befehle setzen voraus, dass `origin` auf das GitHub-Projekt zeigt. Bei einem lokalen Klon zuerst die Remote-URL prüfen und gegebenenfalls den Namen ersetzen.

```sh
git remote -v
git fetch origin main HD
git log --oneline --left-right origin/main...origin/HD
git diff --stat origin/main...origin/HD
git merge-base --is-ancestor origin/main origin/HD
```

Bei Exitcode 0 ist ein Fast-Forward technisch möglich. Für die Review kann der PR direkt von `HD` nach `main` gehen. Bei Exitcode 1 zunächst prüfen, ob `HD` schon vollständig in `main` enthalten ist. Haben sich beide Zweige weiterentwickelt, auf einem Integrationszweig vom aktuellen `main` aus `origin/HD` zusammenführen. In diesem Fall den getesteten Integrationszweig als PR-Quelle verwenden. Bei Konflikten die aktuelle Spiellogik aus `main` und die HD-Zeichenaufrufe gemeinsam erhalten. Auch Cargo.lock und die Build-Skripte prüfen.

## Bewusste Entscheidungen

- **Classic und HD teilen sich den Spielzustand.** Tab muss mitten in einem Dialog funktionieren. Eine Umschaltung darf weder die Seite neu betreten noch die Eingabe, die Zufallsfolge oder den Ablauf eines Spieltags verändern.
- **Das Layout bleibt im ursprünglichen Raster.** Die blauen Flächen, plastischen Rahmen und festen Textbreiten erhalten die Lesbarkeit der Tabellen und die vertrauten Mausziele. Bei langen Namen und Umlauten auf abgeschnittene Zeichen achten.
- **Die zwölf HD-Stadien bleiben erhalten.** Flutlichter und Tafeln sind für die Perspektive dieser Bilder von Hand ausgerichtet. Die Tag- und Nachtansichten aus 1.2.0 bleiben in Classic sichtbar. Ein Austausch des HD-Hintergrunds erfordert eine neue Prüfung der Positionen.
- **Vereinswappen und Szenendaten stammen aus dem Spiel.** Classic behält seine Sprites. [goal_scene.rs](crates/bmp/src/game/goal_scene.rs) übergibt die bereits gespiegelte Szene samt Torwartzuordnung und Trikotfarben an [Pixel-HD 2.0](crates/bmp/src/hd/pixel2). Die HD-Zellen markieren nur den Ausschnitt von 182 × 96. Der Host aktualisiert die Zwischenbilder auch bei unverändertem VGA-Speicher. M schaltet sie während einer Szene für die laufende Sitzung um. N wechselt im HD-Ereignisfenster zwischen Pixel-HD und den Classic-Pixeln desselben Frames. Die Einstellung gilt für die laufende Sitzung. Tab muss ohne Neustart der Szene funktionieren und die Szenenwahl erhalten.
- **HD-Dateien liegen extern.** Das hält die EXE klein und erlaubt den Betrieb ohne installiertes Grafikpaket. Beim Bauen wird der vollständige Bestand für die Prüfsummen benötigt. Die Grafiken können deshalb nur zusammen mit einer dazu passenden Programmversion ausgetauscht werden.

## Plattformen und offene Linux-Prüfung

Der Windows-Direktstart ohne Argumente und das Ausblenden der Konsole gelten nur unter `cfg(all(windows, feature = "windows-portable"))`. Die Importbibliothek unter `windows-x64`, SDL2.dll und das PowerShell-Paket gehören zum Windows-Build. Die HD-Erkennung läuft über den Ressourcenordner neben dem Programm. Das Feature `windows-portable` ist dafür nicht erforderlich.

**Vorgeschlagener Linux-Testlauf, bisher nicht ausgeführt.** Rust und die SDL2-Entwicklungspakete gemäß [Linux-Anleitung](README.md#linux) installieren. Im Projektstamm mit einem frischen Ausgabeverzeichnis und einer beschreibbaren Kopie eigener Mod-2026-Daten arbeiten. `BMP_DATA` vorab auf den absoluten Pfad dieser Kopie setzen.

```sh
set -eu
: "${BMP_DATA:?Pfad zur Mod-2026-Testkopie setzen}"
export BMP_DATA
export CARGO_TARGET_DIR="$(mktemp -d)"
cargo build --locked --release -p bmp --bin bmp
cargo test --locked --release -p bmp --bin bmp -- assets:: hd:: intro::hd:: --test-threads=1
bin="$CARGO_TARGET_DIR/release"
"$bin/bmp" --data "$BMP_DATA" run --nosound
cp -R HD "$bin/HD"
"$bin/bmp" --data "$BMP_DATA" run --nosound
```

Den ersten Start in Classic prüfen und das Spiel beenden. Beim zweiten Start mit frischen Einstellungen HD prüfen. In einem Fenster Tab, Mauspositionen und Größenänderungen testen. Anschließend die gewählte Ansicht nach einem Neustart kontrollieren. Auf Linux besonders auf die Schreibweise von `HD` und allen Pfaden in `hd-files.txt` sowie auf Schreibrechte für `Ansicht.ini` neben dem Datenordner achten. Ein erfolgreicher Testlauf ohne Fenster deckt diese Punkte nur teilweise ab.

## Aufbau

| Bereich | Verantwortung |
| --- | --- |
| [main.rs](crates/bmp/src/main.rs) | Unter Windows aktiviert das Feature `windows-portable` den Direktstart ohne Argumente. `run_portable` sucht Mod-2026-Daten in `data` neben der EXE. Explizite CLI-Argumente laufen weiter durch den normalen Parser. |
| [host.rs](crates/bmp/src/host.rs), [hd.rs](crates/bmp/src/hd.rs) | Tab schaltet die Ansicht um. Beim ersten Start mit vollständigem Paket ist HD aktiv. `Ansicht.ini` liegt neben dem Datenordner. Die Einstellung gehört nicht in einen Spielstand. |
| [gfx.rs](crates/bmp/src/gfx.rs), [video.rs](crates/bmp/src/video.rs), [display.rs](crates/bmp/src/display.rs) | Die VGA-Ausgabe bleibt erhalten. Parallel folgen `hd::Cell`-Einträge den Zeichen- und Kopiervorgängen, auch für verdeckte Seiten und den Bereich unter dem Cursor. `hd_region` ordnet Ausschnitten HD-Grafiken zu. Die Ausgabe skaliert im Verhältnis 4:3 auf Basis von 320 × 240. |
| [hd/](crates/bmp/src/hd), [intro/hd.rs](crates/bmp/src/intro/hd.rs) | `office_art` zeichnet Büro und Kalender, `typeface` die Schrift, `charts` die Diagramme, `facilities` die Anlagen und `press` die Fotos. Das Intro hat eine eigene Zeichenebene. |
| [game/](crates/bmp/src/game) | Die einzelnen Menüs liefern die Kontextinformationen für die HD-Ebene. Beim Verschieben eines Elements auch dessen HD-Bereich, Hintergrundwiederherstellung und Mausziel prüfen. |
| [tools/scene-qa](tools/scene-qa) | Separates Szenenlabor. Die experimentellen Renderer gehören nicht zum Spielstart. Der integrierte Pixel-Renderer benötigt weder das Labor noch dessen Ressourcen. |

## Pixel-HD 2.0 im Live-Spiel

Der Spielcode liegt vollständig in [crates/bmp/src/hd/pixel2](crates/bmp/src/hd/pixel2). Er benötigt keine weiteren Einträge in `hd-files.txt`. Das Szenenlabor unter `tools/scene-qa` bleibt ein separates Werkzeug. Die [Vergleichsseite](docs/hd/README.md#live-spiel) zeigt alle vier Darstellungen derselben Spielminute.

| Schritt | Beim Merge erhalten |
| --- | --- |
| Vorlauf | [live_match.rs](crates/bmp/src/game/live_match.rs) legt mit `show_midfield` und `scene_region` vor der ersten Wartezeit das leere HD-Spielfeld über PIC 8. Sonst blitzt die Classic-Grafik auf. `event_redraw` schließt die Szene. |
| Auswahl | [season.rs](crates/bmp/src/game/season.rs) und [goal_scene.rs](crates/bmp/src/game/goal_scene.rs) liefern geladene TORE-Szenen und vom Port erzeugte Angriffe. Auswahl, Zufallszahlen, Spiegelung, Ton und Wiederholung bleiben beim Spiel. Die HD-Ebene übernimmt die bereits bestimmten Trikotfarben und Torwartpositionen. |
| Bewegung | [motion.rs](crates/bmp/src/hd/pixel2/motion.rs) ordnet Figuren in benachbarten Bildern einander zu. Bei unklarer Zuordnung können Posen springen. [mod.rs](crates/bmp/src/hd/pixel2/mod.rs) berechnet die Zwischenphase aus der Spieluhr. Haltezeiten und Zeitlupe beachten. |
| Ausgabe | [figures.rs](crates/bmp/src/hd/pixel2/figures.rs) und [stadium.rs](crates/bmp/src/hd/pixel2/stadium.rs) zeichnen auf der CPU mit 728 × 384 Pixeln. [hd.rs](crates/bmp/src/hd.rs) ersetzt im markierten Fenster von 182 × 96 nur die sichtbare Darstellung. Die VGA-Seiten bleiben für Classic aktuell. |
| Eingabe | [host.rs](crates/bmp/src/host.rs) behandelt N im HD-Ereignisfenster und M während der Wiedergabe. Tastaturwiederholungen und SDL-Textereignisse dürfen keinen zweiten Wechsel auslösen. Außerhalb der Szene müssen die Buchstaben für Namenseingaben verfügbar bleiben. |

**Abnahme mit [Spieltag.txt](tests/hd/Spieltag.txt)** · Die Befehle und Seeds stehen in [HD.md](HD.md#tests). Vergleiche die Dateien mit der Endung `-hd.png` im selben Lauf. Die Endung bezeichnet die skalierte Ausgabe, auch bei Classic.

- `Vorlauf-Modern` und `Vorlauf-Zurueck` müssen dasselbe leere HD-Stadion zeigen. Nach N bleibt die Classic-Szene von `Vorlauf-Mix` bis `Szene-Mix` aktiv.
- Bei `Tor-Mix` muss der Spielfeldausschnitt mit `Tor-Classic` übereinstimmen und der Rest mit `Tor-Modern`. Bei Faktor 5 im unteren Ereignisfenster beginnt dieser Bereich bei (345, 590) und misst 910 × 480 Pixel.
- `Tor-Mix-Zurueck` muss nach zweimal Tab wieder `Tor-Mix` entsprechen. Nach erneutem N muss `Tor-HD-Zurueck` wieder `Tor-Modern` entsprechen.
- M wechselt zwischen `Tor-Modern` und `Tor-step`. Nach erneutem M stimmt `Tor-smooth` wieder mit `Tor-Modern` überein. Wiederholungen mit R oder W zusätzlich prüfen. Nach einem Neustart sind Pixel-HD und Zwischenbilder wieder aktiv. Nur die globale Ansicht wird in `Ansicht.ini` gespeichert.

## Drei Stellen mit besonderem Prüfbedarf

1. **Berichtsdaten** – In [bmp-game/src/news.rs](crates/bmp-game/src/news.rs) ergänzt `Newspaper.teams` zwei Paare aus Verein und Toren für den Zeitungskopf. Der betreute Verein kommt zuerst, auch bei Auswärtsspielen. Die Berichtserzeugung und Fotoauswahl aus 1.2.0 beibehalten. Bei neuen Konstruktoren beide Paare mitgeben.
2. **Zeitung** – [newspaper.rs](crates/bmp/src/game/newspaper.rs) zeichnet die Classic-Seite und ergänzt den HD-Kopf mit Datum und Ergebnis. [press.rs](crates/bmp/src/hd/press.rs) ordnet PIC 200–229 den 30 HD-Motiven zu. Für die 190 zusätzlichen Fotos liefert `news_photos::own_photo` das gewählte Graustufenbild. Beide Ansichten müssen dasselbe Motiv zum Bericht zeigen. Auf korrekte Helligkeit und die [Bildnachweise](docs/mod2026/photos/SOURCES.md) achten.
3. **Stadion** – In [stadium.rs](crates/bmp/src/game/stadium.rs) zeichnet `stadium_draw_view` die Tag- oder Nachtansicht von 1.2.0 samt Palette und Vereinsfarben. Danach legt `hd_stadium` die HD-Ansicht darüber. Beide Aufrufstellen mit ihren jeweiligen Koordinatenversätzen erhalten. Vier Kapazitätsklassen und drei Zustände ergeben zwölf HD-Bilder. `HD_POSITIONS` enthält je Ausbaustufe die beiden X-Werte und das Y der Flutlichter sowie X und Y der Tafel. Die Werte beziehen sich auf 138 × 81. Die Classic-Auswahl über `board_source` separat erhalten.

## Ressourcen und Auslieferung

**Beim Kompilieren** benötigt [build.rs](crates/bmp/build.rs) die in [hd-files.txt](crates/bmp/hd-files.txt) aufgelisteten 69 Dateien unter [HD/](HD/). Es erzeugt einen Index mit Pfad, Länge und CRC32. Die Regel für `/HD/**` in [.gitattributes](.gitattributes) schützt die Prüfsummen vor Zeilenende-Konvertierung. Bei neuen Dateien die Liste ergänzen und nach jeder Grafikänderung EXE und Paket zusammen neu bauen.

**Zur Laufzeit** prüft [assets.rs](crates/bmp/src/assets.rs) den Ordner `HD` neben der EXE. Fehlt er, startet Classic. Bei einem beschädigten Paket erscheint eine Warnung und Classic bleibt nutzbar. Tests lesen die Ressourcen direkt aus dem Repository. Deshalb den Fallback zusätzlich am gebauten Paket prüfen.

[Build-HD.ps1](tools/Build-HD.ps1) erstellt das Windows-x64-Paket mit SDL2.dll, Lizenzen und Fotocredits. Die passende SDL2.dll wird beim Build als Parameter übergeben. Eigene Originaldaten, erzeugte Mod-Daten, Spielstände, lokale Einstellungen und fertige Spielordner bleiben außerhalb von Git. Zum Erzeugen der lokalen Testdaten einen leeren Zielordner verwenden.

```powershell
./out/BMP-HD/bmp.exe mod2026 build --from "<eigene Originaldaten>" --out "./out/BMP-HD/data"
```

## Spätere Änderungen aus main übernehmen

1. **Zeichenweg verfolgen.** Im betroffenen Modul unter [game/](crates/bmp/src/game) den Classic-Zeichenaufruf und die dazugehörige HD-Zuordnung suchen. Ändert sich eine Bildnummer oder ein Ausschnitt, die Zuordnung bis zum jeweiligen Renderer nachverfolgen. Als Beispiel eignet sich der Weg von `stadium_draw_view` über `hd_stadium` zu `hd_region`.
2. **Neue Inhalte einmal bestimmen.** Text, Werte und Bildauswahl aus dem gemeinsamen Spielzustand übernehmen. Die Zeitung zeigt das Muster für Weiterentwicklungen. Das Spiel wählt das Foto einmal aus, beide Darstellungen verwenden dieselbe Kennung. Für die Anzeige keinen zusätzlichen Zufallswert ziehen.
3. **Grafiken registrieren.** Neue Dateien unter `HD/` mit eindeutigem Dateinamen ablegen. [assets.rs](crates/bmp/src/assets.rs) verwendet nur den letzten Pfadteil als Schlüssel. Pfad in `hd-files.txt` ergänzen, Herkunft und Lizenz dokumentieren und den passenden Renderer aktualisieren. Bei geänderten Bildbögen auch Koordinaten und Ausschnittgrößen prüfen.
4. **Beide Ansichten vergleichen.** Ein passendes Skript unter [tests/hd/](tests/hd/) ergänzen. Unmittelbar vor und nach `key tab` je einen Screenshot aufnehmen. Besonders Mauszeiger, geöffnete Dialoge und den Hintergrund nach dem Schließen prüfen. Anschließend das Paket neu bauen und aus einem anderen Arbeitsverzeichnis starten.

## Abnahme vor dem Merge

- [ ] Standard-Build und Windows-Build mit `windows-portable` prüfen. Die Befehle für SDL2, Cargo und die gezielten Grafiktests stehen in [HD.md](HD.md). Unter Windows x64 bestanden alle 28 ausgewählten Tests einschließlich der Szenentests und des SDL-Fenstertests mit dem Dummy-Treiber.
- [ ] Linux-Build, Grafiktests und interaktiven Fensterbetrieb getrennt protokollieren. Ausstehende Prüfungen als offen kennzeichnen.
- [ ] Im ausgelieferten Ordner mit vollständigem, fehlendem und absichtlich unvollständigem HD-Paket starten. Für diese Prüfungen eine Kopie verwenden. Tab bei Namenseingabe, geöffnetem Menü und im Spiel testen. Ansicht nach Neustart kontrollieren.
- [ ] [Spieltag.txt](tests/hd/Spieltag.txt) auf einer separaten Datenkopie mit den Seeds aus HD.md laufen lassen. Das Spiel speichert automatisch. Mit `BMP_HD_SHOTS=5` entstehen zusätzlich 1600 × 1200 große Bilder mit Endung `-hd.png` für **beide** Ansichten. Der Name vor dieser Endung bezeichnet die aktive Ansicht. Für den Saisonlauf die Variable entfernen.
- [ ] Zeitungsbericht bei Heim- und Auswärtsspiel prüfen. Je ein altes und ein neues Fotomotiv vergleichen. In der Stadionvorschau die zwölf Grundbilder mit den Ausbaustufen kontrollieren und zusätzlich im Spiel zwischen Classic und HD umschalten.
- [ ] Einen älteren Spielstand laden, speichern und bis zum Saisonwechsel spielen. Bei identischen Eingaben und Seeds die Spielstände beider Ansichten vergleichen. Bei zeitgesteuerten Skripten das tatsächliche Spieldatum im Bild prüfen.
- [ ] `git diff --check` ausführen und die Dateiliste auf lokale Daten prüfen. Bei sichtbaren Änderungen [GitHub-Vergleich](docs/hd/README.md) und [lokalen Schieberegler](docs/hd/index.html) gemeinsam aktualisieren.

## Ergebnis der Abnahme unter Linux

Geprüft am 17.12.2026 mit dem Stand 1.3.0 auf Linux x86_64 (SDL2 unter X11, virtueller Bildschirm). Windows wurde am selben Tag unter Wine geprüft. Offen bleiben ein echtes Windows und ein Dauerbetrieb am echten Bildschirm.

| Prüfung | Ergebnis |
| --- | --- |
| Build und alle Tests (`tools/check.sh`) | bestanden |
| Bildvergleich mit dem Original (`tools/visual-check.sh`) | unverändert |
| 23 Skripte aus `tests/hd` mit `BMP_HD_SHOTS` | ohne Fehler durchgelaufen |
| Bildpaare von `Spieltag.txt` (N, M, Tab) | alle wie oben beschrieben |
| Saison bis zum Saisonwechsel, Classic gegen HD | Datenordner mit Spielständen identisch |
| Älterer Spielstand (2041) in HD | geladen, Büro und Stadion geprüft |
| Vollständiger, beschädigter und fehlender HD-Ordner | HD, Meldung mit Classic, Classic |
| Tab bei der Namenseingabe, Ansicht nach Neustart | Eingabe bleibt erhalten, Wahl gemerkt |
| Prozessorlast im Menü | in beiden Ansichten etwa 2 % eines Kerns |
| Windows-Build (mingw, SDL 2.30.11) unter Wine | 66 Skripte mit identischen Bildern und Spieldaten wie unter Linux, Fenster, Tab, HD-Ordner und Umlaut im Pfad geprüft |
| Windows-Build mit `windows-portable` unter Wine | Direktstart mit und ohne Ordner `data` geprüft |

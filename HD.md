# HD-Ansicht

Seit Version 1.3.0 gehört die HD-Ansicht von Weyoune zum Hauptprogramm (Linux und Windows). Sie ergänzt eine optionale HD-Darstellung für Mod 2026. Die Spielmechanik und das Format der Spielstände bleiben gleich.

[Classic und HD vergleichen](docs/hd/README.md)

## Vereinswappen

Das optionale [Wappenpaket](HD/Wappen.zip) enthält 199 SVGs und eine PNG. Beide Ansichten verwenden dieselben Dateien. Ohne Paket bleiben die bisherigen Wappen erhalten. [Vergleichsbilder und Anleitung für eigene Pakete](docs/hd/crests/README.md)

## Ansicht wählen

Standard ist die ursprüngliche Darstellung (Classic). **Tab** wechselt jederzeit zu HD und zurück. Auch der Auswahlbildschirm beim Start bietet „Original“ und „HD“ für Mod 2026 an. Die letzte Wahl steht in `Ansicht.ini` neben dem Datenordner. Nur das Titelbild erscheint immer in HD.

## Pixel-HD 2.0

Aktiviere „Torszenen“ in den Spieleinstellungen. Bei jedem Programmstart verwendet die HD-Ansicht Pixel-HD 2.0 mit Zwischenbildern.

- **N** wechselt während einer HD-Spielszene nur das Spielfeld zwischen Classic und Pixel-HD 2.0. Die Auswahl gilt auch für Wiederholungen und weitere Spiele bis zum nächsten Programmstart.
- **M** schaltet die Zwischenbilder von Pixel-HD 2.0 um. Classic behält die ursprüngliche Bildfolge.
- **Tab** wechselt die gesamte Ansicht. Beim Zurückschalten auf HD bleibt die mit N gewählte Darstellung erhalten.

Der Renderer in [hd/pixel2](crates/bmp/src/hd/pixel2) erzeugt das Bild auf der CPU mit 728 × 384 Pixeln. Er nutzt die Kamera, die Vereinsfarben und die bereits gespiegelten Objekte des Spiels. Zwischenbilder schätzen Bewegungen aus benachbarten Posen. Bei unklarer Zuordnung oder einem großen Sprung des Balls bleibt die Originalposition bis zum nächsten Bild erhalten.

## Windows-Paket bauen

Voraussetzungen sind eine x64 Developer PowerShell für Visual Studio mit Windows SDK, Rust MSVC (getestet mit 1.91.1) und die zur Importbibliothek in `windows-x64` passende SDL2.dll (getestet mit SDL 2.32.10 x64). Verwende einen neuen Ausgabeordner.

```powershell
./tools/Build-HD.ps1 -SdlDll "C:/SDL2/lib/x64/SDL2.dll" -Destination "./out/BMP-HD"
```

Der Befehl nutzt Cargo.lock, das Profil `portable` mit Thin LTO und das Feature `windows-portable`. Er kopiert bmp.exe, SDL2.dll, HD, Start.txt und Lizenzen. Ergänze lokal einen eigenen Mod-2026-Ordner `data` neben bmp.exe. Das Skript fasst keine Spielstände an. Ein Doppelklick auf bmp.exe startet das Spiel. Weder WebP-DLL noch Grafikwerkzeuge sind zum Spielen nötig.

## HD-Ressourcen

Der Ordner `HD` im Repository enthält alle verwendeten WebP-, SVG- und Schriftdateien. `crates/bmp/hd-files.txt` listet die Pfade mit eindeutigen Dateinamen auf. Das Buildskript übernimmt nur Pfade, Größen und CRC32-Prüfsummen in die EXE. Nach Änderungen an den Bildern die EXE und das Paket zusammen neu bauen. Neue Dateinamen auch in die Liste aufnehmen. Die Bildquellen und Lizenzhinweise stehen in `windows-x64/Lizenzen`.

Der Loader prüft den HD-Ordner neben dem Programm, unabhängig von Arbeitsverzeichnis und `--data`. Ein im Quellbaum gebautes Programm (`target/…`) nimmt ohne eigenen Ordner den des Quellbaums. Fehlt er, bleibt Classic aktiv. Bei einer fehlenden oder beschädigten Einzeldatei erscheint eine Meldung mit Dateinamen. In beiden Fällen bleibt die gespeicherte Ansicht unverändert. Tab wechselt bei vollständigem Paket auch im Intro. Das Programm hält die geprüften komprimierten Daten für die Sitzung bereit und rastert die benötigten Menügrafiken pro Skalierung. Die Zeitung dekodiert nur den Bogen zum aktuellen Foto.

Die 17 Motive press-0 bis press-7, stands-0 bis stands-3, camps, camp-player, slate, goal und title-screen wurden mit WebP-Qualität 90 aus den PNG-Mastern konvertiert. Die übrigen 18 WebP-Dateien sind verlustfrei. Die Auflösungen und die Koordinaten der Bildausschnitte bleiben erhalten. Die Original-PNGs werden zum Bauen nicht benötigt. Bei gesetztem `BMP_SOURCE_PNG` vergleicht der Test `resources_match_masters` die dekodierten Bilder mit den gleichnamigen PNGs in diesem Ordner. Ohne diese Variable prüft er das auslieferbare Paket.

## Tests

Setze im Projektverzeichnis den Pfad zur SDL2.dll. Für die Rust-Tests verweist BMP_DATA auf eine Kopie der Originaldaten. Das Spieltagsskript verwendet separat erzeugte Mod-2026-Daten. Die Skripte für Spieltage und Saisonwechsel nur auf einer separaten Datenkopie ausführen, da das Spiel automatisch speichert.

```powershell
$env:PATH = "$(Resolve-Path ./out/BMP-HD);$env:PATH"
$env:CARGO_ENCODED_RUSTFLAGS = @('-L',(Resolve-Path windows-x64).Path,'-Ctarget-feature=+crt-static') -join [char]31
$env:BMP_DATA = (Resolve-Path ./Originaldaten).Path
cargo test --locked --release --target x86_64-pc-windows-msvc -p bmp --features windows-portable --bin bmp -- assets:: hd:: intro::hd:: game::goal_scene:: game::live_match:: window_host_presents --test-threads=1
$env:BMP_HD_SHOTS = '6'
./out/BMP-HD/bmp.exe --data ./Testdaten run --nosound --script tests/hd/Spieltag.txt --shots ./out/Bilder --time 45817 --time2 45841
```

`BMP_HD_SHOTS` aktiviert zusätzlich zum VGA-Bild die skalierte Ansicht. Für den Saisonlauf die Variable entfernen. Die separate Stadionvorschau lässt sich mit `./tools/Stadion.ps1 -Game "./out/BMP-HD" -Output "./Debug"` aus einem vollständigen lokalen Spielordner und dem aktuellen Quellcode neu bauen. Die benötigten Ausschnitte erzeugen die Rust-Tests selbst.

## Titelleiste und Menübuttons

Die Vorlage für die Neugestaltung waren PIC/4.VGA und PIC/3.VGA. Die Zuordnung zu den alten Symbolnummern und die Beschriftung mit Tektur stehen in hd/office_art.rs. Die SVG-Rahmen verwenden dieselbe Steintextur wie der Hintergrund. Der Startbildschirm nutzt HD/backgrounds/title-screen.webp. Die Animationssteuerung des Intros stammt aus BMINTRO. Die HD-Konturen liegen in HD/interface/intro.svg.


Der Test office_assets exportiert bei gesetzter Umgebungsvariable BMP_EXPORT_OFFICE das Logo, den Symbolbogen und die einzelnen Buttons als PNG in den angegebenen Ordner. Das Spiel benötigt diese Exportdateien nicht.

## Schrift und Porträts

Tektur liegt unter HD/fonts. Die SIL Open Font License liegt in Lizenzen/Tektur-OFL.txt. hd::layout behält die ursprüngliche Breite eines Textblocks und gibt jedem Zeichen darin so viel Platz, wie es braucht. Alle Ziffern sind gleich breit. Führende Leerzeichen und Spaltenabstände bleiben erhalten. Die Tests columns_follow_the_letters und raster_dimensions prüfen die Aufteilung und die Masken der 288 Zeichenplätze.

Die vier Motive in HD/managers/Manager-1.webp bis Manager-4.webp wurden anhand von PIC/0.VGA der Originalversion neu illustriert. office_art.rs setzt sie in die ersten vier Plätze des Porträtbogens. Die zusätzlichen Mod-Gesichter verwenden weiterhin die mitgelieferte Darstellung. tests/hd/portraits.txt schaltet im ersten Feld ein Gesicht weiter und zurück und wechselt dann zu Classic.

## Menügrafiken

Die Feldmarkierungen im Logo zeichnet hd/office_art.rs auf dem Rasen. hd/facilities.rs kombiniert die externen Illustrationen mit SVG-Elementen für Stadion, Aufstellung, Bank, Sponsoren, Bilanz, Spiellevel und Highscore. Die Sponsorenzeichen sind stilisierte Interpretationen der kleinen Vorlagen. Der Test facility_artwork exportiert die Bögen und freigestellten Pokale bei gesetzter Umgebungsvariable BMP_EXPORT_FACILITIES. Die Vergleichsskripte unter tests/hd arbeiten mit einer separaten Kopie der Mod-Daten.

## Training, Auslosung und Kalender

hd/facilities.rs kombiniert die Vektorgrafiken mit den externen WebP-Motiven. Die Karte für geschlossene Trainingslager verwendet die gleichen Bilder und Bewertungen mit einer zusätzlichen Spinnwebengrafik. Die Auslosung übernimmt das Timing des Spiels. draw.svg enthält die Tafel mit der Walze, drum.svg die vier Phasen der beiden bewegten Anzeigen. Der Highscore verwendet einen Ausschnitt aus goal.webp.

Die Spielstufen, Aufstellungsnummern und Kalendertage werden nach den sichtbaren Konturen der Ziffern zentriert. Die Tageszahl hat nur in Modern keinen Punkt. Die Skripte Training.txt, Lager.txt, System.txt und Auslosung.txt unter tests/hd prüfen zusätzlich die Punktevergabe, Lagerauswahl, den Regler und die laufende Auslosung.

## Werbetafeln und Trikotdruck

Die zehn Zeichen in HD/interface/marks.svg und hd/facilities.rs orientieren sich an den Motiven von PIC/32.VGA, dem Software-2000-Vorspann sowie der Kron-Vorlage. Die großen Werbetafeln haben einen einfarbigen Hintergrund. Die Brustaufdrucke werden vor dem Hinzufügen der Hintergrundfarbe abgezweigt und per Alphakanal auf das Spielerbild gelegt. Der Exporttest legt sie zusätzlich als Trikot-*.png ab. tests/hd/Werbung.txt prüft den Wechsel der markierten Werbetafel, tests/hd/Sponsoren.txt den Vertragsabschluss und tests/hd/Stadion.txt den Zahlenwähler beim Tribünenausbau.

## Regler, Eingabefeld und Symbole

Die Spielstärke (Einsatz) und das Jugendbudget verwenden dieselbe Skala in HD/icons/quit.svg. Cell::meter setzt den senkrechten Balken für Werte von 0 bis 34. HD/interface/ball.svg enthält das neue Ballmotiv. Die beiden gelieferten Vorlagen software2000.webp und amiga-joker.webp werden in hd/facilities.rs beim Aufbau der Werbetafeln und der Trikotaufdrucke eingelesen. Die rote Variante des Managers für die Bestätigung beim Beenden wird aus dem Bürosymbol erzeugt. tests/hd/Eingabe.txt erfasst die Eingabe, die Bestätigung des Namens und die Rückfrage beim Beenden.

## Spieltag und Zeitung

HD/match/match.svg enthält die Zeitbalken. hd/facilities.rs entnimmt Karten, Foul und Tor aus HD/match/referee.webp und die Uhr aus HD/match/stadium-clock.webp. hd::sprite wählt die Ereignisse aus Bild 8 einzeln aus. Die Trage bleibt in der Originalgrafik. Das Spielfeld verwendet bereits im Vorlauf die über N gewählte Darstellung. HD/match/bild_38.webp liefert das originale Punktraster, die Ziffern und das grüne Statistikfeld. Die Beschriftungen werden in HD ergänzt. Der Zeitungskopf in HD/newspaper/masthead.svg erhält seine Schrift aus hd/facilities.rs und game/newspaper.rs. Der zugehörige Bericht liefert die Mannschaften und Tore aus Sicht des Managers. Das Datum stammt aus dem Spielkalender. Die Daten werden nur für die Anzeige gehalten und verändern das Speicherformat nicht.

Das Skript [Spieltag.txt](tests/hd/Spieltag.txt) erfasst Tab, N und M während des Spieltags. Die [Übergabe](uebergabe.md#pixel-hd-20-im-live-spiel) beschreibt die erwarteten Bildpaare.

## Besondere Spieltage

Die beiden Motive aus HD/interface/special-dates.webp ersetzen in Modern die Bilder 41 und 42. Der Test special_date_pictures ruft alle drei Termine direkt auf. Mit BMP_EXPORT_DATES als Zielordner und BMP_HD_SHOTS=6 werden die Vergleichsbilder gespeichert.

## Stadion und Debug-Vorschau

Die Bilder 9 bis 20 sind in HD/stadium/stands-0.webp bis HD/stadium/stands-3.webp nach Kapazität angeordnet. Jede Datei zeigt von oben nach unten die drei Zustandsgruppen. HD/stadium/lamps.webp und HD/stadium/boards.webp enthalten jeweils drei transparente Ausführungen. Die Ausstattung wird in drei Größen gerendert. Die Classic-Tortafeln werden aus den Spalten für den Zustand und den Zeilen für die Größe von Bild 40 gelesen.

Stadion-Debug.exe ist eine separate Windows-Vorschau. Mit Tab oder Classic und HD lässt sich die Darstellung wechseln. Der Test stadium_preview_matrix erzeugt die 192 Kombinationen in beiden Ansichten mit dem Spielrenderer und speichert identische Bildteile nur einmal. Classic verwendet die unveränderten Aufnahmen. In HD setzt die Vorschau die transparenten Motive aus dem Testexport Ausbau.png auf das leere Stadion. Die Positionen gelten pro Kapazitätsklasse und Ausstattungsgröße für alle Zustände. Beide Masten bewegen sich in X spiegelbildlich und in Y gemeinsam. Ziehen oder ± verschiebt die Motive. Werte kopieren liefert die aktuelle Auswahl und die geänderten Positionen als Tabelle in Spielpixeln (138 × 81, linke obere Ecke). Die Änderungen gelten nur bis zum Schließen. Die Vorschau greift auf keine Spielstände zu. Nach Änderungen an den Grafiken oder dem Renderer in der oben beschriebenen Build-Umgebung aus dem Quellcodeordner neu erstellen.

    .\tools\Stadion.ps1

## Zeitungsfotos

Die HD-Ansicht verwendet für PIC 200 bis 229 jeweils ein eigenes, KI-generiertes Schwarz-Weiß-Motiv im Stil der Sportpresse der frühen Neunziger. Die Zuordnung zu den acht Bilddateien HD/newspaper/press-0.webp bis HD/newspaper/press-7.webp steht in hd/press.rs. Der Renderer hält nur das gerade verwendete Motiv in der gewählten Ausgabegröße vor. Die ergebnisabhängige Auswahl kommt aus Version 1.2.0. Mit BMP_DATA und BMP_EXPORT_NEWS exportiert der Test all_news_photos die 30 Motive und eine Übersicht.

Die 190 zusätzlichen Pressefotos in Version 1.2.0 bleiben in beiden Ansichten demselben Spielbericht zugeordnet. HD skaliert die mitgelieferten Graustufenbilder auf die Ausgabegröße. Die Urheber und Lizenzen stehen in docs/mod2026/photos/SOURCES.md.

Classic verwendet die Tag- und Nachtansichten von 1.2.0. HD nutzt weiterhin die zwölf eigenen Stadionbilder mit den abgestimmten Positionen für Flutlicht und Anzeigetafel.

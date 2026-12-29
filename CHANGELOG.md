# Changelog

## 2.0.0 · Windows und Review von 1.4.0 aus

[Features, UI und Bugfixes](docs/CHANGES-2.0.md) · [Datenpakete erstellen](DATAFORMAT.md) · [Editorhandbuch](tools/editor/HANDBUCH.md) · [Bilder](docs/qa/README.md) · [Build](docs/BUILD-2.0.md)

[Bildvergleich für CRT, Saisonabschluss und die neuen Anzeigetafeln](docs/qa/Rueckblick.md)

- HD zeigt Tore auf einer grünen und Fouls auf einer roten SVG-Anzeigetafel unter dem Stadiondach. Die Tafel setzt den Schriftzug direkt in der gewählten Sprache. Die Classic-Grafiken bleiben unverändert.
- In Classic und HD zeigt ein Klick auf den Managerkopf bei **Neues Spiel** alle Porträts des Pakets. Esc oder Rechtsklick schließt die Auswahl. **Zurück** führt ins Hauptmenü, ein Rechtsklick bei vollständiger Vereinswahl zur Levelauswahl.
- Die Spielstandvorschau zeigt Wappen, Verein, Manager, Saison, Liga und Tabellenplatz. Bei mehreren Managern wechselt ein Klick auf die Vorschau den angezeigten Manager. Im Ladedialog des Hauptmenüs lädt ein Rechtsklick auf eine MAN-Datei den Spielstand direkt.
- Die HD-Menüs zeigen größere Spinnweben bis an die innere Rahmenecke und eine kleine Spinne am Faden.
- Unter **Pakete → Neu ohne Vorlage** startet der Editor mit integrierten fiktiven Daten und fünf eigenen transparenten WebP-Trophäen. Der Assistent funktioniert auch bei leerem Paketordner. **Neu aus Vorlage** übernimmt weiterhin das geöffnete Paket.
- BMP2026Eddi legt im Saisonwechsel-Assistenten neue Pakete für die Folgesaison an. Die Abschlusstabellen lassen sich manuell oder per CSV erfassen. Auf- und Abstieg folgen den Paketregeln und gewählten Relegationssiegern. Die Vorschau enthält alle Ligen und den Pool. Der Entwurf unterstützt Transfers und wird vor dem Export durch das Spiel geprüft.
- Für neue moderne Karrieren und die Altersberechnung verwenden Spiel und Editor das Paketjahr aus `competitions.json` (2026 bis 2099). Die bisherige Saison und der historische Start bleiben erhalten. Die Matchberechnung bleibt unverändert.
- Im Stadioneditor und in der Vereinsvorschau zeichnet der Pixel-HD-Renderer die echten Stadionprofile einschließlich Dach, Tribünen und Banden. Die zwölf Ausbauansichten verwenden den Bildausschnitt und das Seitenverhältnis des Spiels. Die Classic-Zuordnung berücksichtigt Größe und Zustand.
- Der Szeneneditor zeigt eine grafische Zeitleiste, anklickbare Einzelbilder, Lauf- und Ballwege, halbtransparente Nachbarbilder und Sprung- und Kontaktmarkierungen. Die Poolprüfung vergleicht Bildfolgen und Ballwege. Die Vorschau verwendet die Vereine und Stadionprofile des gewählten Pakets.
- Korrigiert wurden die gespiegelte Kamera im Editor, die Zuordnung der Trikotfarben, das Laden indizierter Classic-Grafiken und das Verschieben von Tonmarken. Reines Durchblättern markiert keine Änderungen. Eine fehlende Classic-Quelle öffnet nicht mehr versehentlich das allgemeine Archiv.
- BMP2026Eddi erstellt im Paket-Assistenten anhand einer geöffneten Vorlage neue Pakete. Ein eigener Entwurf trennt diese Arbeit von der Vorlage. Der echte Paketlader prüft die Kopie vor dem Export. Paketdateien und vorhandene Spielstandordner sind gegen Wiederverwendung geschützt.
- Unter Daten & CSV und in der Werkstatt lassen sich Kader der aufgeführten Vereine oder aller 64 Slots vollständig ersetzen. Die Vorschau nennt Namen und Spielerzahlen je Verein. Einzelkorrekturen behalten ihren eigenen Importmodus.
- Die fünf Länderpakete, der Generator und der Classic-Import verwenden Datenformat 1.0 mit BMP2026 ab 2.0.0. Spiel und Editor prüfen beide Versionsangaben. Altarchive ohne diese Angaben bleiben lesbar.
- Die Editor-Werkstatt ergänzt Vereinsprofile, Transfers mit zwei Kadern, einen Ligaplan zum Ziehen, Vorschauen aus dem Spiel, eine Paketprüfung, Testspiele in einem eigenen Ordner, CSV für sechs Tabellen, Rückgängig und Wiederherstellung.
- Fehler beim Vereinetausch behoben. Wappen und Stadionzuordnung folgen jetzt dem Verein über Ligagrenzen hinweg.
- Die Datenformat-Dokumentation enthält die Feldreferenz für bmp-data/2, die Zuordnung der Vereinsnummern, fünf Paketvorlagen, eine ausführbare Testliga und Hilfe bei Ladefehlern.
- Einstellungen für Spiel, Grafik, Sprache, Classic-Quelle, Pixel-HD und letzte Paketwahl stehen zentral in settings.ini. Altwerte werden beim ersten Start übernommen.
- Fünf Länderpakete. bundesliga-26-27.bmpdata behält die Kennung mod2026 und den bisherigen Spielstandordner. Die fiktive Liga wird nicht ausgeliefert.

### Features seit 1.4.0

| Funktion | Classic | HD | Bedienung und erwartetes Verhalten |
|---|---|---|---|
| **Vollbild** | Ja | Ja | Grafik → Vollbild schaltet zwischen Fenster und randlosem Desktop-Vollbild um. Das Seitenverhältnis bleibt erhalten. |
| **CRT** | Ja | Ja | Die RGB-Maske mit weicher Lichtstreuung und dunkleren Rändern ist separat zuschaltbar. Standardmäßig aus. |
| **Scanlines** | Ja | Ja | Grafik → Scanlines legt horizontale Abdunklungen über das fertige Bild. Unabhängig von Vollbild, Grafikstil und Szenenwahl einstellbar. |
| **16:9** | Nein | Ja | Grafik → Ratio oder F8. Standard ist 4:3. In Classic ist der Schalter gesperrt. Beim Zurückwechseln zu HD gilt wieder die gespeicherte HD-Breite. |
| **Paarungen der eigenen Liga** | Ja | Ja | Im Managerbüro auf die Spieltagsanzeige klicken. Die Paarungen öffnen sich in der Spielklasse des aktiven Managers. Das Kalenderblatt zum Weiterspielen bleibt separat. |
| **Tabelle der eigenen Liga** | Ja | Ja | Auf die Platzierungskurve im Büro klicken. Die Gesamttabelle der aktuellen Liga öffnet sich ohne Umweg über das Tabellenmenü. |

Die beiden Büroverknüpfungen gehören zum Mod-Spielbetrieb. „Classic“ bezeichnet hier die Oberfläche nach dem Import. Die Liga wird bei jedem Klick aus dem aktiven Manager gelesen. Das gilt auch bei einem Wechsel der Person im Hot Seat und nach einem Auf- oder Abstieg.

**Technik für die Durchsicht**

- `crates/bmp/src/game/graphics.rs` behandelt die Schalter. `host.rs` übernimmt die Wahl ins Fenster. `video.rs` setzt den Vollbildmodus und rendert die Scanlines. Die Speicherung liegt in `settings.ini` unter `[Grafik]` mit `vollbild`, `scanlines` und `ratio`.
- `crates/bmp/src/hd/wide.rs`, `wide/pages.rs` und `wide/windows.rs` passen Positionen, Hintergründe, Tabellenbreiten und Trefferflächen an. Der 3×3-Block bleibt kompakt, die Live-Tafeln beginnen links. Dialoge und Mauskoordinaten wechseln gemeinsam. [QA nach Bildschirmgruppe](docs/qa/README.md)
- `crates/bmp/src/game/office.rs` ordnet in `desk_link` die Anzeige den Paarungen und die Kurve der Tabelle zu. Die vorhandenen Ansichten aus `tables.rs` werden wiederverwendet. Der Rand zwischen beiden Zielen und der Postbereich bleiben frei.

### UI und Bedienung seit 1.4.0

- **Start und Karriere.** Gemeinsame Paketauswahl vor Neues Spiel und Laden, gelbe Auswahl, fünf sichtbare Zeilen, zweizeilige lokalisierte Beschreibungen. Ein Rechtsklick in der Vereinsauswahl führt zurück. Die Paket-ID bestimmt den Speicherordner für alle Manager derselben Karriere.
- **Darstellung.** Tab wechselt die Oberfläche, N den Szenenstil und M die Zwischenbilder. Das Grafikmenü ist im Startbild und rechts von den bisherigen Einstellungen erreichbar. Classic verwendet die importierten Schalter, HD eigene skalierbare Varianten.
- **Lesbarkeit.** Überarbeitete Rahmen für Porträts und Wappen, dezenteres Mittelfeld, hervorgehobene Angebote, sichtbare Gesamtstärke beim Überfahren der Transferliste, mehr Abstand hinter Tabellenplätzen. Texte und Bildbeschriftungen berücksichtigen DE, EN und IT.
- **Live-Spiel.** Eigene Länderpräsentationen, Pokale, Flaggen und Szenenhintergründe. [Aktuelle Ansichten der fünf Länder](docs/qa/Final.md) und [technische Übersicht einschließlich Pixel-HD, Ton, Editor und Datenformat](docs/CHANGES-2.0.md).

### Bugfixes aus den Meldungen seit 1.4.0

| Meldung | Ursache und Änderung | Abnahme |
|---|---|---|
| **Jugendausgaben zeitweise unleserlich** · HD | Der Betrag wurde mit einem fest eingetragenen Versatz von 96 im Zeichensatz aufgebaut. `game/training.rs` verwendet in `training_draw_cost_bar` jetzt die tatsächliche Zahl der Schriftplätze `hd::SLOTS`. Die Kostenformel blieb gleich. Die Korrektur war im 2.0-Zweig bereits enthalten. | Den gemeldeten Fall in Saison 2 am 2. Spieltag aufrufen. Bei gleichem Reglerstand mit Tab wechseln und Betrag, Trennzeichen und Zentrierung vergleichen. Der konkrete Spielstand wurde für diese Nachprüfung nicht mitgeliefert. |
| **Gelbe Karte beim Gegner meldet nur „Ein Spieler“** · Classic und HD | Der bisherige Namensvergleich wertete auch einen gleichnamigen Spieler in einem anderen Kader als Abgang. `game/live_match.rs` prüft jetzt zusätzlich den ursprünglichen Kader des anderen Vereins. Bei einem Namensvetter bleibt der Name sichtbar. Bei einem leeren Platz, fehlenden Daten oder einem erkannten Vereinswechsel erscheint der Gegner mit dem festen Kaderplatz, etwa „ABC (Kader 5)“. Der Platz ist keine Trikotnummer. | Namensgleichheit, Vereinswechsel, leerer letzter Platz und fehlender Kader sind als Testfälle erfasst. Gelb-Rot, Rot und Verletzungen verwenden dieselbe Zuordnung. Der Zufallszug und die Zuordnung der Karte in der Simulation bleiben unverändert. |
| **Falsche Farbrichtung beim Einsatz** · HD | Der Einsatz hat in `HD/icons/quit.svg` einen eigenen Verlauf `effort`. Links steht Grün für niedrigen, in der Mitte Gelb für mittleren und rechts Rot für hohen Einsatz. Der Jugendbalken behält seine eigene Richtung. Die Korrektur war bereits enthalten. | In der Mannschaftsansicht Minimum, Mitte und Maximum anklicken. Den Marker in 4:3 und 16:9 prüfen. Classic verwendet die importierte Originalgrafik. |

**Grenze der Namenszuordnung.** Die KI liefert einen Platz im Ausgangskader. Der Spielstand enthält keine durchgängige eindeutige Personen-ID für diese Ereignisse. Nach Transfers kann ein Name deshalb mehrdeutig bleiben. Die Anzeige zieht keinen zufälligen Ersatzspieler und ändert weder Kartenstatistik noch Spielstand.

#### Torszenen wiederholen sich trotz großer Auswahl

- **Bisher** ersetzte der Mod bei normalen Angriffen mit 90 Prozent Wahrscheinlichkeit die gezogene Datei durch eine live berechnete Szene. Zehn Grundmuster lieferten unterschiedliche Bewegungen, aber häufig ähnliche Angriffe. Für die Dateien gab es keine Sperre gegen Wiederholungen. Das galt auch bei ausgewählter Classic-Quelle.
- **Ab 2.0 im portablen Paket** läuft jede Datei in ihrer Gruppe einmal, bevor der nächste Durchlauf beginnt. Tore, vergebene Chancen, Elfmeter und Sonderszenen bleiben getrennt. Das HD-Archiv liefert 42 reguläre Tore und 42 Fehlversuche. Pro Durchlauf kommen zehn bzw. neun live berechnete Varianten dazu. Bei aktivierten importierten Szenen stammen die Bewegungen vollständig aus dem ausgewählten Archiv.
- **Grenzen.** Die Zahl der Dateien ist größer als die Zahl der unterschiedlichen Angriffsarten. Ähnliche Abläufe bleiben möglich. Der Verlauf gilt für die laufende Sitzung. Ein Neustart beginnt eine neue Auswahl. Einzelne Sondergruppen enthalten nur eine Datei.
- **Review.** Die Auswahl liegt in `crates/bmp/src/game/scene_pool.rs`. `season.rs` übergibt den Sitzungskontext. `goal_scene.rs` lässt zuerst die ursprüngliche Ziehung laufen. Manuelle Wiederholungen verbrauchen keinen weiteren Eintrag. Die Matchengine und ihre Zufallsfolge bleiben unverändert. [Details und Testfälle](interface.md#szenenauswahl)

### Regression und Review

- Die Tests `desk_links_leave_the_frame_and_mail_free` und `opponent_booking_distinguishes_namesakes_transfers_and_empty_slots` prüfen die Klickgrenzen und die Zuordnung gegnerischer Karten.
- `video::tests::graphics_modes_sdl` prüft im SDL-Testfenster Fenster/Vollbild/Fenster, Scanlines an und aus sowie 640×480, 960×720 und 1280×720. Die manuelle Beobachtung auf einem echten Monitor bleibt ein separater Prüfschritt.
- [Build und Testbefehle](docs/BUILD-2.0.md) · [Editorhandbuch](tools/editor/HANDBUCH.md) · [Details gegenüber 1.4.0](docs/CHANGES-2.0.md)

## 2.0.0 · Weitere Änderungen nach Entwicklungsstand

- BMP2026Eddi im Spielordner mit eigener Classic-Ansicht und Import im Hintergrund. Die Porträt- und Pokalvorschau nutzt einen Zwischenspeicher. Beim Ersetzen importierter Vereinswappen bleiben die indizierte Palette und 38 × 38 Pixel erhalten.
- Konsolenimport direkt mit `bmp2026.exe --import-classic` und einem Pfad zur Originalinstallation. Optional Vereinsdaten und originale Torszenen übernehmen. JSON-Ausgabe und Rückgabecode für Skripte.
- Bundesliga 26-27 und die fiktive Oberliga 26-27 nutzen wie England, Italien, Spanien und Frankreich SVG-Flaggen und fünf getrennte WebP-Trophäen. Eigene Farbpaletten für Liga und Pokal. Spaniens Ligatitel liegt im unteren roten Streifen. Der vertikale Versatz ist mit `leagueTitleOffsetY` im Paket editierbar. Bei den beiden deutschen Paketen, England und Spanien erweitert 16:9 nur die Seiten (flagExtendEdges). Der Editor unterstützt beide Präsentationsformate.
- Einheitliche Schriftgröße für die Paketliste in Classic und HD. Pro Paket eine Überschrift und zwei Beschreibungszeilen ohne Ligazahlen und Relegationsangabe.

- Neues Hauptmenü nach dem Titelbild in Classic und HD. Vier Aktionen, fünf sichtbare Datenpakete, Blättern mit Bankpfeilen und gelbe Auswahl. Paketdaten liefern die Kurzbeschreibung in Deutsch, Englisch und Italienisch. Neue Karriere und Laden verwenden dieselbe Auswahl.

- Version 2.0.0 für den Workspace und die Anzeige im Spiel. Das Grafikmenü verwendet die Schalter der Spieleinstellungen in Originalgröße. In Classic stammen die Schalter aus Bild 33 der importierten Ressourcen, in HD aus options.svg.

- Neues Grafikmenü rechts neben den bisherigen Einstellungen im Diskettenmenü. BMP/HD, Bildformat, randloses Vollbild, Scanlines, Torszenenstil, individuelle Stadien und DE/EN/IT sind während der Karriere umschaltbar. Die BMP-Oberfläche kann jetzt auch Pixel-HD-Szenen anzeigen. Der Highscore bleibt am bisherigen Platz. Spielstände und Simulation bleiben unverändert.

- HD 16:9. Archivnavigation unter die Daten gerückt und den Schatten durchgezogen. Kader und Transferangebote passen ihre Spalten getrennt an. Vertragsfenster am Kader ausgerichtet. Sponsorenangebot und Finanzübersicht teilen die Rahmenkanten. Die Dateiauswahl nutzt zwei getrennte Spalten mit Platz für die Markierung. Rückfragen und kurze Ladefehler erscheinen im Bereich der Dateiliste. In beiden Bildformaten mehr Abstand nach der Archivplatzierung und eine hellere Seitennummer in der Dateiauswahl.

- HD 16:9. Kreditfragen und Eingabewerte bleiben zusammen. Die Zeilen der Bank und des Stadionausbaus reagieren auch in den verbreiterten Bereichen auf Klicks. Die Saisonbilanz und Vertragsliste erhalten mehr Platz. Der Titeljubel verwendet das aktive Seitenverhältnis, der Endbildschirm bleibt durchgehend schwarz hinter der Schrift. In Pixel-HD tragen Sanitäter den Spieler auf dem aktuellen Rasen. In beiden Ansichten folgt nach der Platzierung im Saisonbericht ein Abstand.

- Bei vorzeitig beendeter Schweigeminute stehen die beiden letzten Zeilen in 4:3 und 16:9 mit Abstand zum Rahmen.

- 16:9 in der HD-Karriere. Live-Tafeln links beginnend in zwei festen Spalten verbreitert, Wappen und Mauspositionen gemeinsam verschoben, Spieluhr und Ereignistext zusammengehalten. Wettbewerbsmotive setzen Lichtstrahlen und Linien fort. Weihnachts- und Geburtstagsrahmen verbreitert, Managerkopf und Wappen bei Sponsor- und Finanzmeldungen weiter rechts. Keine Änderungen an Spielsimulation, Matchablauf oder Speicherformat.

- HD-Breitbild für weitere Dialoge und Detailansichten. Spieloptionen, Rückfragen, Spielerprofile, Gegnerinfos und Taktiktafel behalten ihre Proportionen über dem breiten Hintergrund. Eigene Aufteilung für Laden und Speichern, Post, Highscore, Kontoauszug, Ligaphase und Pokalauslosung. Die Maus berücksichtigt die Position des aktiven Fensters.

- Kompaktere HD-Untermenüs mit seitlichen Rändern, durchgehenden Trennlinien und zentrierten Trainingslagern. Stadionansicht in 16:9 leicht verbreitert, Bankspalten weiter getrennt, Diagrammhintergrund im Managerverlauf verlängert. Tabellenplätze haben mehr Abstand zum Namen. Archiv und Ligastatistik verwenden in Classic und HD den Bürohintergrund unter den Schaltflächen.

- HD-Breitbild für weitere Untermenüs, darunter Kader, Transfers, Training, Trainingslager, Stadion, Bank, Sponsoren, Wettbewerbe, Statistiken und Einstellungen. Porträt links und Wappen rechts mit gleichen Außenabständen. Lange Vereinsnamen bleiben in der Tabellenansicht zusammen.

- HD-Büro mit vertikal zentrierten Anzeigen und angepassten Klickflächen. Die feine Linie neben dem Diagramm entfällt.

- Optionales Breitbild in HD mit F8. 4:3 bleibt der Startwert und das feste Classic-Format. In 16:9 zeigt die Vereinsauswahl neun Wappen. Das Büro behält den kompakten 3×3-Block. Der Rasen des Logos reicht bis zum breiten Rahmen. Die Ligatabelle nutzt größere Spaltenabstände. Nicht angepasste Ansichten bleiben zentriert. Die Maus berücksichtigt die zusätzlichen Abstände.

- Datenpakete lassen sich per `enabled` im Manifest oder über eine lokale `<id>.disabled`-Datei ausschalten. Spielstände bleiben erhalten.
- Bundesliga 26-27 enthält 26 zusätzliche Managerporträts. Die vier gemeinsamen und die 26 zusätzlichen HD-Bilder verwenden WebP mit 621 × 621 Pixeln und Qualität 92. Classic verkleinert die zusätzlichen Motive auf 40 × 40 Pixel. Andere Pakete können eigene Porträts mitbringen.

- Bundesliga 26-27 ist beim ersten Programmstart vorausgewählt. Gemeinsame HD-Grafiken bleiben beim Paketwechsel im Speicher.

- Paketwahl ausschließlich im Hauptmenü. In der Vereinsauswahl führt Rechtsklick zurück. Weiter oder Enter öffnet nach der Vereinswahl die Spieleinstellungen.

- Italien 2026 mit 200 SVG-Vereinswappen, italienischen Farben und eigenen Pokalgrafiken für Meisterschaft und Coppa Italia ergänzt.

- Das Standardpaket heißt **Bundesliga 26-27**. Die ID `mod2026` und der Speicherort der Karrieren bleiben erhalten.
- [Ligaprofil](DATAFORMAT.md#ligazusammenstellung) mit 18 oder 20 Vereinen je Liga, 0 bis 4 direkten Absteigern, entsprechend vielen Aufsteigern und zwei unabhängig schaltbaren Relegationen. Kalender, Stärkegruppen, Tabellenmarkierungen, Saisonübergänge und Import verwenden das Profil. Die eigentliche Matchsimulation bleibt unverändert. Gespeicherte Karrieren sind gegen einen Wechsel der Regeln unter derselben ID geschützt.

- Pixel-HD glättet beim Dribbling in generierten Mod-2026-Szenen den wiederkehrenden Rücksprung von Ball und Schatten. Die Drehrichtung folgt der korrigierten Bewegung. Die Korrektur betrifft nur zwei Innenpositionen je erkanntem Dreierschritt. Originale TORE-Dateien, Classic, Spieltempo und Spielberechnung bleiben unverändert. Der Bewegungstest prüft beide Spielrichtungen, Tore und Fehlschüsse sowie die Zwischenbilder.

- Eigenständiges Windows-Werkzeug [BMP-QA](tools/regression/README.md) für reproduzierbare Vergleiche mit v1.4.0 ergänzt. Es baut isolierte Testprogramme aus beiden Quellständen und schreibt HTML, JSON und komprimierte Verlaufsdaten. Die Spiel- und Matchlogik bleibt unverändert.
- [Erster vollständiger QA-Vergleich](tools/regression/ERGEBNIS.md) vom 21.12.2026 mit sechs Karrieren je Version über je fünf Saisons. Alle 5.187 Zustandspaare stimmten bytegenau überein. Alle 16 Prüfungen bestanden, einschließlich Saisonwechsel, Wiederholung, Fortsetzen von 1.4.0-Spielständen, Classic-Import und Pakettrennung.

- HD-Liveansicht mit skalierbarer Anzeigetafel einschließlich Punktmatrix, Ergebnisziffern, Wappenrahmen und Statistikfeldern. Die bisherige WebP-Datei entfällt als Laufzeitabhängigkeit. Classic bleibt unverändert.

- [Ligastruktur](docs/mod2026/data/README.md#competitionsjson) ergänzt. Länderkennung, Anzeigenamen, Startplätze, Spieltage, Punkte, Auf- und Abstieg, Relegation, Aufstiegspool und nationaler Pokal stehen in `competitions.json`.
- Der Mod-Generator prüft vor dem Schreiben die Liga-IDs und Startplätze aller 64 nationalen Vereine gegen das Mod-2026-Profil. Spielregeln, Matchengine und Spielstände bleiben unverändert.

### Classic-Import und Grafikformat

- Gemeinsames Manifest bmp-assets/2 für HD und Classic mit Dateigrößen und CRC32. Classic speichert indizierte PNGs, Paletten und Schriftmetriken. Bisherige Archive und VGA-Wappen bleiben lesbar.
- Classic verwalten.cmd bietet getrennte Importe von Grafikressourcen und Vereinsdaten, Archivprüfung, Konvertierung, Aktivierung, HD-Prüfung und Szenenauswahl. Identische Importe werden wiederverwendet, beschädigte Archive bleiben erhalten.
- Die Windows-Ausgabe enthält weiterhin nur die HD-Ressourcen und das allgemeine Material. Importierte Originaldaten und Spielstände werden nicht mitgeliefert.

### Textbreiten in Classic und HD

- 330 Hinweise in Englisch und Italienisch geprüft und 106 betroffene Übersetzungen angepasst. Die [Prüfliste](docs/i18n/textbreiten-poc2.tsv) enthält die bisherigen und die neuen Texte. Der Sprachtest meldet noch 94 englische und 148 italienische Hinweise. Er vergleicht unter anderem mit der deutschen Wortbreite und den ursprünglichen Spaltenanfängen.
- In Tabellen, Vertragsangaben, Finanzen und Statuszeilen stehen bei Platzmangel Abkürzungen mit Punkt. Überlange übersetzte Spielereignisse und Spieltagsüberschriften wechseln für die betreffende Zeile zur kleinen Schrift.
- Die Transferübersicht zeigt die Altersangabe in der gewählten Sprache. Bei Platzmangel kürzt die Anzeige den Herkunftsnamen mit Punkt. Das Spielbein erscheint auf Italienisch als S oder D.

### Bedienung, Darstellung und Sprachen

- In „Neues Spiel“ nutzen Wappen und Managerporträt denselben Rahmen und dieselbe quadratische Bildfläche mit 38 × 38 logischen Pixeln. Das Büro behält den bisherigen Ausschnitt.
- Ohne Classic-Import bleiben die Symbole beim Wechsel des aktiven Rahmens sichtbar. Das Füllzeichen für Zahlen behält seine Breite und wird in der Ersatzschrift unsichtbar dargestellt.

- Im Mod-Büro öffnet der Spieltag die Paarungen und die Verlaufskurve die Gesamttabelle der eigenen Liga. Beide Direktzugriffe funktionieren mit Classic und HD.
- HD unterscheidet Mittelfeld in gedecktem Sandton und Angriff in Gold. Bei offenen Angeboten erscheint der Spielername weiß auf Blau. Die bestehende Gesamtstärke beim Überfahren der Transferliste bleibt in beiden Ansichten verfügbar.
- HD zeigt den Einsatz von Grün über Gelb zu Rot. Die Jugendförderung behält den umgekehrten Verlauf. Die Ziffern verwenden den richtigen Startindex im HD-Zeichensatz.
- Die Zeitung verwendet in Deutsch, Englisch und Italienisch dieselben 140 Spielsituationen für Schlagzeilen und Berichte. Englische und italienische Vorlagen berücksichtigen unter anderem Spielverlauf, Platzverweise, Verletzungen, Trainerreaktionen und Saisonentscheidungen. Die deutschen Textvarianten, der Zufallszustand und die Vorlagenhistorie bleiben erhalten.
- Classic verwalten.cmd bietet die Sprachwahl vor dem Spielstart. Importdialoge und Paketauswahl verwenden die gespeicherte Sprache. Externe Kataloge ergänzen die eingebauten Übersetzungen.
- HD zeichnet den Apostroph in italienischen Minutenangaben korrekt. Classic übersetzt beide Nein-Schaltflächen, Geschwindigkeitsregler, Tor- und Foulmotive und die Rekordliste. Die Beschriftung des DFB-Pokals berücksichtigt die gewählte Sprache.
- Übersetzte Bildbeschriftungen unter anderem für die Classic-Menüs, Einstellungen, Einsatz, Jugend, Anzeigetafel, Zeitung und Werbung. Der Classic-Import bleibt auf der Festplatte unverändert. Die HD-Tor- und Foulmotive erhalten sprachabhängige Beschriftungen. Der Zeitungstitel bleibt innerhalb seines Felds.
- QA unter Windows mit dem Mod-2026-Paket. Beim Vor- und Zurückblättern in den vier Pokalansichten ließ sich die gemeldete Verdunklung nicht reproduzieren. Kein zusätzlicher Eingriff in die Paneldarstellung.

### Datenformat bmp-data/2

- Mod 2026 wird als vollständiges Datenarchiv mit Trikots, Verbandsdaten und europäischen Startfeldern ausgeliefert. Die eingebetteten Vorgaben bleiben für ältere Pakete und den bisherigen Port erhalten. Vereine verwenden `previousTable` statt eines auf eine Saison festgelegten Schlüssels.
- Ligabezeichnungen, Kurztexte, Menü-Icons, nationaler Pokal und Titeljubel kommen aus dem Profil. Die Paketauswahl zeigt den Namen aus dem Manifest. Die Übernahme klassischer Vereinsdaten verwendet das zuletzt ausgewählte reguläre Paket als Vorlage und übernimmt dessen Slotzuordnungen.
- Wappen in der HD- und Classic-Darstellung verwenden die Paketgrafiken. Stadionprofile sind optional. Der Lader prüft unter anderem die Startplätze, Verbände, Trikotfarben und Wappenzuordnung. `poc-check` rendert alle Paketwappen zur Kontrolle und schreibt keine Spielstände.
- Neue Werkzeuge `tools/build_dataset.py` und `tools/test_dataset.py` für Erzeugung und Prüfung ohne Rust-Neubau. Der Paketwechsel erfordert einen Neustart. Das bisherige Speicherformat und die Berechnungen für Liga, Europapokal und Match bleiben erhalten.
- Grenzen des Profils sind in DATAFORMAT.md beschrieben. Eine geänderte Länderbezeichnung allein erzeugt keine neue Liga mit eigenen Regeln. Das bestehende Startjahr und die slotgebundenen Ausgangswerte für das Vereinsrenommee bleiben fest.

### Portable Daten und Ressourcen

- [Datenvertrag und Build](DATAFORMAT.md) für ZIP-Datenpakete mit Vereins-, Spieler-, Liga-, Wappen- und Stadiondaten. Der Spielstart wählt ein Paket, merkt die ID und trennt Spielstände nach Paket.
- Meisterschale und DFB-Pokal liegen mit den europäischen Trophäen im Paket. Die nationale Pre-Match-Gestaltung wird aus der Paketkonfiguration gelesen.
- Eigenständiger HD-Start mit Tektur, HD-Intro, Stadionton, 94 generierten Szenen und 30 HD-Porträts. Für das HD-Porträt gilt ein eigener Bildausschnitt mit geschütztem Innenrand. Classic behält die bisherige Darstellung.
- Optionaler Windows-Import aus der DOS-Installation. Grafiken, Schrift und Szenen werden separat von den optionalen Vereinen, Spielern und Wappen gespeichert. Keine importierten Spielstände, Programme oder Musik.
- Unveränderte Spiel- und Matchregeln. Keine Änderungen an alten Windows-Ordnern. Die folgenden 1.5.0-Einträge dokumentieren den Zwischenstand.

## 1.5.0 · Historischer Zwischenstand

Basis ist das Release v1.4.0 (8f3d1f39). Die Änderungen gelten für Mod 2026.

### HD-Spieltagsanzeige

- Liga, Nachholspiele und Relegation zeigen zentrierten Text auf Schwarz-Rot-Gold ohne Lichteffekt. Die Meisterschale erscheint erst beim Titelgewinn. DFB-Pokal und Europapokale erhalten eigene Farben und die großen vorhandenen Trophäen, auch bei Elfmeterschießen und Titelgewinn.
- Bei parallelen europäischen Spielen werden die Wettbewerbe der aktiven Manager zusammen angezeigt. Ohne beteiligte Manager erscheinen alle angesetzten Europapokale.
- Vier HD-Ankündigungen für Ligaspiel, DFB-Pokal, Europapokal und Relegation. Nachholspiele zählen zur Liga. Unter den europäischen Trophäen steht auch bei nur einem Wettbewerb „Europapokal“. Die Relegation zeigt Schwarz-Rot-Gold ohne Trophäe.
- Winterpause, Saisonende und Classic bleiben unverändert.

### Saisonabschluss

- Classic und HD zeigen einmal pro Saison eine blätterbare Sonderausgabe mit Meister, Pokalsiegern und Ligabilanzen. Es folgen Auf- und Absteiger nach der Relegation sowie der Goldene Schuh für die Torschützenkönige der drei Ligen.
- Jeder Manager erhält einen persönlichen Rückblick mit Rang, Punkten, Toren und Zuschauerschnitt sowie eine Übersicht über gewonnene Titel und den Kontoverlauf bis zur Saisonabrechnung. Bei älteren Spielständen mit lückenhaftem Kassenbuch gilt der erste erfasste Stand.
- Linksklick oder Pfeil rechts blättert weiter, Rechtsklick oder Pfeil links zurück. Esc beendet den Rückblick. Die Darstellung ist unabhängig vom Torszenenstil. Die Seiten folgen dem Layout der Statistiken. Classic verwendet die Bitmap-Schriften in 4:3 und ein eigenes Pixelsymbol für den Goldenen Schuh. Automatisches Spiel überspringt die Seiten. Es gibt keine zusätzliche Spielszene oder Meisterfeier.

### Build 009 · Fanblöcke

- Verletzungen und Karten übernehmen Stadion, Wettbewerb und Platzzustand der laufenden Partie. Bei Classic-Menüs mit HD-Spielszenen werden Gelb, Rot, Gelb-Rot, Foul, Tor und beide Uhren in HD dargestellt. Transparente Bereiche des Classic-Mauszeigers lassen die HD-Szene sichtbar.

- Die Unterränge zeigen wehende Fahnen mit fünf Mustern und gestreifte Schals in den jeweiligen Trikotfarben. Belegte Plätze bestimmen die Standorte.
- Nach einem Tor springt der zugehörige Block zeitversetzt auf. Die Bewegung folgt der Szenenzeit und benötigt keine Zufallszahlen aus der Simulation.
- `fans=0` schaltet die Animation ab. Build 008 bleibt über `settings.ini` wählbar. Classic, Spielregeln, Ballbahn und Szenenformat bleiben unverändert.

### Build 008 · Rasen

- Jahreszeit und Platzqualität bestimmen die Farbe und sichtbare Abnutzung in Pixel-HD. Regen und Schnee verstärken die Spuren mit zunehmender Spielzeit.
- Bei KI-Heimspielen steigt die Wahrscheinlichkeit für einen schlechten Rasen mit tieferer Spielklasse. Die neue Voreinstellung ist `ki_los=auto`. Die Optionen 0 und 1 bleiben verfügbar.
- Eigene Plätze behalten ihren Zustand. Classic, Spielberechnung und Spielstände bleiben unverändert.

### Wappen und Stadionton

- Optionales HD/Wappen.zip mit 199 SVG-Wappen und einem PNG. Classic verwendet eine heruntergerechnete Fassung. Ohne Archiv bleiben die bisherigen Wappen verfügbar.
- HD/sound ergänzt die Spielgeräusche um Zuschauer, Torschüsse, Kopfbälle und Reaktionen mit mehreren Varianten. Quellen und Bearbeitungen stehen in HD/sound/Quellen.txt. Die Titelmusik bleibt unverändert.

### Pixel-HD im Spiel

- Die Szenen nutzen den aktuellen Renderer mit neun Funktionsstufen. Build 009 ist voreingestellt. Ältere Stufen sind für Vergleiche gedacht.
- Spielpaarung, Trikots, Zuschauerzahl, Platzqualität, Wettbewerb und Heimverein steuern die Darstellung. Wetter, Flutlicht, Fanblöcke, Personal, Banden und Jubel ergänzen die Szenen.
- 64 deutsche Vereine und Real Madrid haben Stadionprofile. Beim eigenen Verein schaltet das Profil ab 54.000 fertiggestellten Plätzen frei. Vier neutrale Finalstadien haben Vorrang.
- Acht Titelfeiern für Meisterschaft, Pokale und Triple verwenden die tatsächlichen Ergebnisse. Die Szenen ändern weder Spielstände noch die Simulation.

[Anbindung und Einstellungen](interface.md) · [Stadien](Stadien.md) · [Archivformat](Stadionformat.md)

# BMP 2.0.0 · Review gegenüber 1.4.0

Vergleichsbasis ist **v1.4.0** (`8f3d1f39`). Die Zwischenstände unter 1.5.0 gehören zum Vergleich. Der Branch ist ein Integrationsvorschlag. Die Freigabe und der Merge liegen beim Hauptprojekt.

[Alle Bildvergleiche](qa/README.md) · [Hauptmenü](qa/Final.md) · [Editorhandbuch](../tools/editor/HANDBUCH.md) · [Paketformat](../DATAFORMAT.md) · [Szenenschnittstelle](../interface.md) · [Detailchronik](../CHANGELOG.md)

[CRT-Effekt im Vergleich](qa/Rueckblick.md#crt-effekt) · [Saisonabschluss in drei Ansichten](qa/Rueckblick.md#saisonabschluss) · [Tor und Foul in drei Sprachen](qa/Rueckblick.md#hd-anzeigetafeln)

## 1. Features

### Grafik und Direktzugriffe

**Randloses Vollbild** und **Scanlines** lassen sich unabhängig voneinander in Classic und HD verwenden. **16:9** ist eine zusätzliche HD-Ansicht. Sie ist über F8 und über das Grafikmenü erreichbar. Die Vorgabe bleibt 4:3. Im Büro öffnen ein Klick auf den Spieltag die Paarungen und ein Klick auf die Platzierungskurve die Gesamttabelle der Liga des aktiven Managers. Beide Wege funktionieren in Classic und HD.

[Implementierung und Abnahme im Changelog](../CHANGELOG.md#features-seit-140)

### 1.1 Start, Installation und Trennung der Daten

1.4 hatte bereits HD und einen Szenenpfad. Die portable Ausgabe von 2.0 bringt den HD-Bestand, eigene Bewegungsdaten, Texte und fünf spielbare Länderpakete mit. Sie startet ohne installierte DOS-Fassung. Wer Classic möchte, wählt beim ersten Start eine eigene Installation oder öffnet später die Verwaltung. Das Paket enthält weder private Spielstände noch importierte Classic-Archive oder Titelmusik.

| Bestandteil | Verantwortung | Einstieg für die Durchsicht |
|---|---|---|
| bmp2026.exe | GUI, Spiel, Classic-Import, Paketaktivierung und Prüfkommandos | crates/bmp/src/main.rs, package/mod.rs |
| BMP2026Eddi.exe | Eigenständige Anwendung für Paketautoren | tools/editor/src/main.rs |
| data/packages | Vereins- und Spielerdaten, Wettbewerbe, Wappen, Präsentationen, optionale Porträts und Stadien | package/profile.rs, bmp-game/src/mod2026/ |
| data/texts | Englische und italienische Kataloge, deutsche Ausgangstexte im Programm | lang.rs, package/captions.rs, translations |
| assets/HD | Gemeinsam genutzte Grafik und Schrift, Manifest mit Größe und CRC32 | assets.rs, package/bundle.rs |
| assets/General | Generierte Bewegungsdaten und Stadiongeräusche | package/media.rs, bmp-sound/src/mixer.rs |
| assets/Classic | Optionale lokale Importe | package/import.rs, library.rs, dialogs.rs |
| saves/&lt;id&gt; | Karriere und Ligaprofil je Paket | game/load_game.rs, package/mod.rs |

Die Auslieferung wird mit `tools/package_poc.py` aus einer Positivliste erzeugt. Eine lokale Sicherung neben einem Datenpaket gelangt so nicht in die Ausgabe. Die fünf Archive können einzeln ersetzt werden. Die fiktive Liga bleibt außerhalb der Auslieferung.

### 1.2 Datenpakete, Ligasystem und Speichergrenzen

| Datei | ID für Start und Spielstände | Auswahl |
|---|---|---|
| bundesliga-26-27.bmpdata | mod2026 | Bundesliga 26-27 |
| england-2026.bmpdata | england-2026 | Premier League 26-27 |
| frankreich-2026.bmpdata | frankreich-2026 | Ligue 1 26-27 |
| italien-2026.bmpdata | italien-2026 | Italien 2026 |
| spanien-2026.bmpdata | spanien-2026 | LaLiga 26-27 |

- Der Dateiname der Bundesliga ist bewusst eine Ausnahme. Der Leser akzeptiert auch die frühere Datei `mod2026.bmpdata`. Bei beiden Namen gewinnt die neue Datei. Für die neue Datei lautet der lokale Sperrmarker `bundesliga-26-27.disabled`. Vorhandene Karrieren bleiben unter `saves/mod2026`. Für eigene Ableger eine neue ID verwenden.
- Das ZIP-Format `bmp-data/2` unterscheidet Formatversion und Spielversion. Beim Start werden die Manifeste ausgewertet. Das vollständige Laden erfolgt bei der Auswahl. Die Prüfung umfasst u. a. Identität, Profil, Medien und verfügbare Ressourcen. Format 1 bleibt über Kompatibilitätswege lesbar. Ein fehlendes Stadionprofil führt zur generischen Ansicht.
- `manifest.enabled=false` und die benachbarte Datei `.disabled` sperren eine Auswahl. Die lokale Sperre überstimmt ein aktives Manifest. Das letzte verfügbare Paket wird wiederhergestellt. Fehlt es, hat die Bundesliga Vorrang, danach werden weitere reguläre Pakete vor Importen berücksichtigt.
- `competitions.json` definiert drei Ebenen mit je 18 oder 20 Teams, 34 oder 38 Runden, direkten Abstiegsplätzen und optionaler Relegation. Die darunterliegende Liga liefert den entsprechenden Aufstieg. Liga 3 tauscht mit dem Pool und hat kein Relegationsduell. Insgesamt bleibt es bei 64 nationalen Slots. Das ist keine beliebige Erweiterung der Ligapyramide.
- `Ligaprofil.json` merkt sich Größen, direkte Wechsel und Relegation. Bei abweichendem Profil und vorhandenen MAN-Dateien blockiert der Start unter derselben ID. Der Schutz erkennt keinen inhaltlichen Tausch zweier Vereine bei gleicher Ligastruktur. Slotreihenfolge und Identität bleiben deshalb beim Paketautor.
- Änderungen an `bmp-game` betreffen unter anderem Ligaprofil, Saisonübergang, Pokale, Verbände, Trikots, Kaderdaten und Berichte. Für den Merge besonders die Tabellenindizes, Aufsteiger, Spieltage und Pokalplätze prüfen. Eine geänderte Ligagröße verändert den Kalender. Die Einstellungen für Negativzinsen wirken auf die Finanzen. Eine Gleichheit aller Länder mit der deutschen Referenz ist kein sinnvoller Test.

### 1.3 Gemeinsame Einstellungen

Die portable Sitzung legt `settings.ini` neben der EXE an. Der erste Start übernimmt vorhandene Werte. Der Writer liest vor Änderungen den aktuellen Bestand, ergänzt den betroffenen Bereich und ersetzt die Datei über eine temporäre Datei. Schalter verwenden 0 und 1. Die Reihenfolge und Kommentare sind beim Schreiben nicht garantiert. Programme vor manuellen Änderungen schließen.

| Bereich | Felder und Wirkung |
|---|---|
| Start | paket, sprache (de, en, it) |
| Grafik | ansicht (Modern oder Classic), ratio (4:3 oder 16:9), vollbild, scanlines, crt, szenen (HD oder BMP), stadion, zwischenbilder |
| Spiel | halbzeit1 bis 3, ergebnisse1 bis 3, tabelle1 bis 3, torszenen, pokal, europa, nachholspiele, zeitung, blenden |
| Spiel | tempo von 0 bis 70, sponsoren, transfers, rekorde, negativzins |
| Assets | classic (Archivname oder off), szenen (HD oder Classic als Quelle der Bewegungsdaten) |
| Pixel-HD | build, ki_los, wetter, licht, jubel, titel, fans, personal, banden, effekte |

**Wichtig beim Umstieg.** Ohne zentrale Datei liest das Spiel Paket.ini, Classic.ini und Szenen.ini aus dem Hauptordner sowie Ansicht.ini, Grafik.ini, Sprache.ini und Pixel-HD.ini aus saves. Danach zählt die zentrale Datei. Die alten Dateien bleiben stehen. Beim Update in einen neuen Ordner müssen die alten Einstellungen vor dem ersten Start zusammen mit den benötigten Archiven übernommen werden. Das Kopieren der INI allein kopiert keine Ressourcen.

Der Bereich Spiel wird bei der ersten Karriere gefüllt. Fehlt ein Schlüssel, gilt zunächst der Wert des neu erzeugten oder geladenen Zustands. Gespeicherte Präferenzen haben beim Laden Vorrang. Die bestehende MAN-Struktur speichert weiterhin ihre Optionswerte. Schwierigkeitsgrad, Laufzeit, Manager und Vereine bleiben karrierebezogen. Die separate Editor-INI dient dem Werkzeug. Die klassischen Entwickleraufrufe mit externem Datenverzeichnis behalten ihre bisherigen Wege. Zuständig sind `bmp-formats/src/preferences.rs`, `bmp/src/settings.rs`, `game/disk.rs` und `game/load_game.rs`.

### 1.4 Spielszenen und Stadionton

- [Szenenauswahl](../interface.md#szenenauswahl) mit getrennten Durchläufen je Ergebnis und Szenengruppe. Der frühere 90-Prozent-Anteil live erzeugter Angriffe entfällt im Paketspiel. Jede passende Datei wird vor dem erneuten Auffüllen einmal verwendet. Bei importierter Classic-Quelle entfallen live erzeugte Ersatzangriffe.

- Die Darstellung erhält über den Spielkontext Paarung, Heimverein, Wettbewerb, Trikots, Zuschauer und Platzdaten. Die Bildfolge und das Spielergebnis kommen aus unterschiedlichen Schichten. Für die Prüfung den Einstieg in `game/goal_scene.rs`, die Zeitsteuerung in `host.rs` und die Darstellung in `hd/pixel2` getrennt lesen.
- Die eigenständige HD-Ausgabe erzeugt 94 Szenen. Importierte Bewegungsdaten lassen sich unabhängig vom Grafikstil auswählen. Dadurch ist beispielsweise HD mit importierten Bewegungen möglich. Der Schalter Torszenen im Spielmenü entscheidet, ob die Szenen überhaupt erscheinen.
- Die Saisonsonderausgabe in Classic und HD umfasst drei gemeinsame Seiten für Zeitung, Ligawechsel und Goldenen Schuh sowie zwei Seiten je Manager für Saisonbilanz, Titel und Kontoverlauf. Das Spiel zeigt sie nach der Relegationsentscheidung vor der Highscore-Auswertung. Linksklick blättert weiter, Rechtsklick zurück und Esc beendet den Rückblick. Es gibt keine zusätzliche Spielszene.
- Pixel-HD verwendet standardmäßig Build 009. Fahnen und Schals folgen den besetzten Plätzen. Bei Toren jubelt der zugehörige Block zeitversetzt. Die vorherigen Stufen bleiben für Vergleiche erreichbar. Zwischenposen, Bewegungsrichtung und Ballführung werden in der Darstellung berechnet. Bei der Abnahme Dribbling, Schusskontakt, stehende Frames, Spiegelung, Wiederholung und Übergang zur Anzeigetafel getrennt prüfen.
- Stadionprofile, generische Varianten, Fanblöcke, Füllstand, Personal und Banden werden passend zur Partie kombiniert. Für den eigenen Verein gilt die Schwelle von 54.000 fertiggestellten Plätzen. Finalprofile haben Vorrang. Der Stadion-Schalter betrifft die individuellen Kulissen. Ein deaktiviertes Profil entfernt die Zuschauer nicht.
- Internationale Spiele erhalten Wettbewerbsgestaltung und Flutlicht. Vier Finalprofile unterscheiden nationalen Pokal, Champions League, Europa League und Conference League. Die Rasenfarbe berücksichtigt Jahreszeit, Platzqualität und Wetter. Spuren nehmen im Spiel zu. Bei KI-Heimspielen ist schlechterer Rasen in niedrigeren Klassen wahrscheinlicher.
- Torjubel und acht Titelvarianten nutzen den bereits feststehenden Ausgang. Fünf allgemeine Varianten, zwei Champions-League-Varianten und eine Triple-Szene. Die kurze Schlusssequenz sperrt die Umschaltung. Bei einem knappen Titelgewinn auf Siegerzuordnung, Gegnerreaktion und anschließende Rückkehr achten.
- Stadionbett und Ereignisse verwenden verschiedene Aufnahmen für Zuschauer, Schüsse, Kopfball und Torreaktionen. Herkunft und Verarbeitung stehen in `assets/General/sound/Quellen.txt`. Die Tonmischung betrifft die Ausgabe. Keine externe Titelmusik in der Auslieferung.

### 1.5 Classic, Lokalisierung und Editor

Classic wird als lokales Archiv konvertiert. Indizierte PNGs bewahren die Palettenreihenfolge, Schriften ihre Metriken. Die Verwaltung prüft einzelne Archive, wechselt die aktive Auswahl und kann ältere Archive umwandeln. Bei gleichen Daten werden vorhandene Archive wiederverwendet. `bmp2026.exe --help` erklärt die drei Importumfänge. Beim Import der Vereinsdaten in das deutsche Profil rücken die letzten zwei der zweiten und dritten Liga nach unten. Keine DOS-Spielstände werden importiert.

Deutsch ist die Ausgangssprache. Englisch und Italienisch umfassen Menüs, Zeitungsberichte, Bildtexte und Paketbeschreibungen. Bei fehlender lokaler Kurzbeschreibung greift Englisch. Bereits gespeicherte Nachrichten ändern sich nicht rückwirkend. Die feste Zeichenbreite und die verfügbare Pixelbreite werden getrennt berücksichtigt. Die Breitenliste liegt im Repository unter `docs/i18n/textbreiten-poc2.tsv`.

Der Editor hat eine eigene Anwendung, ein eigenes Cargo-Manifest und eigene Tests. Er arbeitet an denselben Paketen wie das Spiel. Der Classic-Import verwendet die mitgelieferten Programme. Die Vorschau bindet Teile des Pixel-HD-Quellcodes über eine Brücke ein. Bei geänderten Typen beide Builds prüfen. [Handbuch](../tools/editor/HANDBUCH.md) und [technische Schnittstelle](../tools/editor/interface.md) ergänzen sich.

## 2. UI

### Hauptmenü und Navigation

![Classic](qa/bilder/HomeClassic.png)
![HD 4 zu 3](qa/bilder/Home43.png)
![HD 16 zu 9](qa/bilder/Home169.png)

Vier Schaltflächen öffnen Neues Spiel, Laden, Grafik und Beenden. Rechts stehen fünf Pakete im Bankdesign. Gelb markiert die Auswahl. Die Liste blättert bei weiteren Einträgen. Der Titel und zwei kurze Textzeilen ersetzen die ursprüngliche Anzeige der Tabellenparameter. In der Vereinsauswahl führt Rechtsklick zurück. Der gemeinsame Paketkontext verhindert gemischte Hot-Seat-Karrieren.

### Grafik und Bedienung

| Eingabe | Verhalten |
|---|---|
| Tab | Classic und HD bei verfügbarer Classic-Installation wechseln |
| F8 | HD zwischen 4:3 und 16:9 umschalten. 4:3 ist Standard |
| N | Szenenstil umschalten, sofern Classic verfügbar ist |
| M | Während der Szene Zwischenbilder umschalten |
| Grafik im Diskettenmenü | Rechts von den Spieleinstellungen. Der Highscore bleibt an seinem Platz |
| Spieltag im Büro | Paarungen der eigenen Liga |
| Verlauf im Büro | Eigene Tabelle |

Vollbild, CRT und Scanlines stehen beiden Ansichten zur Verfügung. Classic bleibt bei 4:3. Die HD-Breitbildwahl bleibt beim Wechsel gespeichert. Die Schalter folgen dem Einstellungsmenü, in Classic mit importierten Schaltflächen. Die Sprache ist während der Karriere änderbar.

### Breitbild nach Bildschirmgruppe

| Gruppe | Gestaltung und Prüfschwerpunkt |
|---|---|
| [Büro und Untermenüs](qa/Revision.md) | Kompakter 3×3-Block, Porträt links und Wappen rechts mit gleichen Außenabständen. Mittlere Anzeigen vertikal ausrichten. Zusätzlicher Platz in Vereinsauswahl und Logo. |
| [Dialoge](qa/Breitbild-Dialoge.md) | Fenster, Post, Spielerprofile, Taktik, Konten, Pokalauslosung und Rückfragen. Trefferflächen mit der sichtbaren Position verschieben. |
| [Karriere](qa/Karriere.md) | Live-Tafeln links in zwei Spalten. Uhr, Wappen, Text, Karten und Ereignisse zusammenhalten. Parallelspiele und Hot Seat prüfen. |
| [Saisonwechsel](qa/Saisonwechsel.md) | Kredit, Verträge, Saisonbilanz, Verletzung, Titel und Abschluss. Keine gestreckten Köpfe oder angeschnittenen Zahlen. |
| [Archiv und Transfers](qa/Archiv-Transfers.md) | Navigation, getrennte Spalten, Vertragsdialog, Sponsoren und Dateiliste einschließlich Fehlermeldungen. |
| [Grafik](qa/Grafikmenue-2.0.0.md) | Aktive Schalter, gesperrtes Verhältnis und Sprachwechsel. |
| [Ergänzende Prüfung](qa/Audit-169.md) | Grenzfälle und Rückfragen aus dem Breitbild-Audit. |

Die Länderpakete liefern SVG-Flaggen und getrennte Pokalmotive. Liga und Relegation verwenden Text, im Pokal steht die Trophäe im Vordergrund. Farben und der vertikale Textversatz sind paketbezogen. Spaniens Überschrift weicht dem Wappen aus. Nationale Präsentationen dürfen nicht aus einem zuvor gewählten Paket übernommen werden.

## 3. Bugfixes und reproduzierbare Prüfungen

| Beobachtung | Änderung | Nachprüfung |
|---|---|---|
| Bundesliga verdrängte die letzte Wahl | Verfügbare gespeicherte ID hat Vorrang | Italien wählen, neu starten, Italien deaktivieren und erneut starten |
| Ansicht und Schalter verteilten sich auf mehrere Dateien | Gemeinsamer Leser und Writer für den portablen Start | F8, Sprache, Tempo und Meldungen ändern, neu starten und eine ältere Karriere laden |
| Falsche Motive nach Paketwechsel | Paketgebundene Caches werden beim Wechsel verworfen | Gleichen Wappenslot bei zwei Ländern und zurück ansehen |
| Porträt überdeckt Rahmen | HD-Ausschnitt begrenzt, Innenabstand berücksichtigt | Alle vier Managerplätze und Zusatzporträts im Zoom prüfen |
| Menübild verschwindet beim Druck | Schaltflächenzustand und Neuzeichnung korrigiert | Drücken, wegziehen, loslassen und zurückkehren |
| Füllzeichen vor einstelligen Zahlen | Darstellung von Zahlen und Leerstellen korrigiert | Kader, Gehälter, Statistiken und Vertragslaufzeiten vergleichen |
| Zu ähnliche Positionsfarben und zu kräftiges Mittelfeld | Gedämpfte Abstufung in HD, hoher Einsatz rot | Mannschaft, Aufstellung und Einsatzschieber öffnen |
| Transferdaten schwer vergleichbar | Stärke beim Überfahren in beiden Ansichten, hellere Angebotsnamen in HD | Spieler mit und ohne Angebot prüfen |
| Jugendkosten in HD unleserlich | Schriftplatzversatz über hd::SLOTS in training_draw_cost_bar statt der Konstanten 96. Unveränderte Kostenberechnung. | Saison 2, Spieltag 2 bei gleicher Reglerstellung in beiden Ansichten prüfen. |
| Gelbe Karte für „Ein Spieler“ beim Gegner | opponent_label berücksichtigt gleichnamige Spieler im anderen Ursprungskader. Bei fehlendem Namen oder erkanntem Abgang erscheinen Verein und Kaderplatz. Diese Darstellung gilt auch für Gelb-Rot, Rot und Verletzung. | Namensvetter, Abgang und leere Slots in game/live_match.rs getestet. Der Platz ist keine Trikotnummer. |
| Falsche Farbrichtung beim Einsatz | Eigener HD-Verlauf von Grün für minimalen über Gelb zu Rot für maximalen Einsatz. | Beide Enden und Mittelstellung in der Mannschaftsansicht prüfen. |
| Wechselnder Pokalhintergrund | Neuzeichnung der HD-Flächen überarbeitet | In den Pokalmenüs mehrfach vor- und zurückblättern. |
| Schwarze Flächen bei Archiv und Verlauf | Hintergrund, Verlauf und Schatten an die Breite angepasst | Archivseiten und Managerdiagramm in beiden Verhältnissen öffnen |
| Verkürzte Linien oder verrutschtes Guthaben | Trenner und Kontostand an die Panelgrenzen angepasst | Transfers, Verträge, Paarungen und Optionen vergleichen |
| Text am Rand bei abgebrochener Schweigeminute | Abstand in den letzten Zeilen vergrößert | Früh abbrechen und beide Seitenverhältnisse prüfen |
| Ball springt beim Mitführen | Kontaktfolge der generierten Szenen und Zwischenbewegungen überarbeitet | Dieselbe Szene mit und ohne Zwischenbilder abspielen |
| Originalbild blitzt beim Einstieg auf | Übergang und Szenenebene im HD-Pfad angepasst | Erstes und letztes Bild bei mehrfacher Wiedergabe beobachten |

Die letzte Spalte ist eine Abnahmeliste. Die Galerie bündelt frühere Entwicklungsstände. Ein Screenshot beweist weder korrekte Klickflächen noch Timing oder den Ausgang einer Partie.

## 4. Review und Testgrenzen

1. Zunächst Daten und Defaults mit `git diff v1.4.0...HEAD -- crates/bmp-game crates/bmp-formats` prüfen. Schwerpunkt auf Profilgrenzen, Ergebnisberichten, Zufallsverbrauch und Saisonübergang.
2. Paketaktivierung, Spielstandordner und Import isoliert durchsehen. Schreibzugriffe unter `saves`, `assets/Classic`, `data/packages` und `settings.ini` beachten. Bei manuellem Kopieren nur gleiche IDs und Regeln zusammenführen.
3. Rendering, Eingabe und Audio getrennt prüfen. Der Szeneneditor teilt sich Rust-Module mit dem Spiel. Die Bildvergleiche dienen als zusätzliche Sichtprüfung.
4. Zum Schluss alle fünf Pakete prüfen, je eine Karriere anlegen und wieder laden. Classic auf einer eigenen Testinstallation importieren. Bei einer geänderten Ligastruktur unter einer vorhandenen ID muss die Schutzprüfung greifen.
5. Die frühere [Mehrsaisonprüfung](../tools/regression/ERGEBNIS.md) umfasste sechs Läufe mit jeweils fünf Saisons, 5.187 Zuständen und 2.073 Ergebnisanzeigen. Der damalige Stand trug intern 1.5.0. Das Ergebnis gilt für diese Referenzläufe. Ein erneuter vollständiger Abgleich des finalen 2.0-Builds steht aus. Linux und macOS wurden hier nicht praktisch abgenommen.

[Build und aktuelle Testabdeckung](BUILD-2.0.md)

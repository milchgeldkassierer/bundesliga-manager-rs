# Mod 2026 · 2.0.0 · Pixel-HD

## Bedienung

Im portablen Spiel stehen diese Werte in settings.ini unter [Pixel-HD]. Änderungen gelten beim nächsten Start. Ohne Datei gelten die mitgelieferten Standardwerte. Tab wechselt die gesamte Ansicht, N die Spielszenen in HD, M die Zwischenbilder. Bei der kurzen Titelfeier sind die Umschalter gesperrt.

| build | Ab dieser Stufe verfügbar |
| --- | --- |
| 001 | Pixelspieler, Bewegung und generische Stadien |
| 002 | Wetter, Derby-Atmosphäre, Publikum und Personal |
| 003 | Torjubel beim ersten Abspielen |
| 004 | Auslastung und vier neutrale Finalstadien |
| 005 | Meisterschaft, Pokale und Triple als Titelszenen |
| 006 | Sechs Vereinsprofile mit IDs 0, 1, 10, 20, 24 und 65 |
| 007 | Alle 64 deutschen Vereine und Real Madrid |
| 008 | Jahreszeiten, gestaffelte KI-Rasenqualität und Abnutzung im Spiel |
| 009 | Bewegte Blockfahnen und Schals in Teamfarben, gestaffelter Torjubel im Fanblock, Standard |

Mit `fans=1` folgen die Fahnen der Sitzbelegung. Der Jubel läuft vom äußeren Blockrand zur Mitte der Tribüne. Die Zuordnung folgt der Mannschaft, auch bei gespiegelter Kamera. Ohne bekannte Torschützenseite bleibt es bei der normalen Bewegung. Mit `fans=0` bleibt die Tribüne statisch. Zum Vergleich mit der bisherigen Darstellung in `settings.ini` unter `[Pixel-HD]` den Wert `build=8` setzen und das Spiel neu starten.

Die Builds sind kumulative Funktionsstufen im aktuellen Renderer. Sie reproduzieren keine historischen Einzelbilder. Auch 006 verwendet die aktuellen Profile. Das separate Szenenlabor bleibt unabhängig.

| Schlüssel | Werte |
| --- | --- |
| ki_los | auto für die Spielklasse ab Build 008, 0 für guten KI-Platz, 1 für gleichverteilte Auslosung von 1 bis 6 |
| wetter | auto nach Monat und Partie, 0 klar, 1 bewölkt, 2 Regen, 3 Schnee, 4 Nebel |
| licht | auto nach Wettbewerb, 0 Tag, 1 Flutlicht |
| jubel, titel, fans, personal, banden, effekte | je 0 aus oder 1 an, innerhalb der gewählten Stufe |

## Saisonabschluss

Der Saisonrückblick in `hd/review.rs` nutzt gemeinsame Daten für Classic und HD. Classic zeichnet die geladenen Bitmap-Schriften auf 640 × 480 Pixeln, HD nutzt 960 × 720 oder 1280 × 720. Ohne HD-Archiv ersetzt eine Meistertafel das Zeitungsfoto. Die manuellen Karrieren verwenden sie unabhängig vom Torszenenstil. Das Archiv liefert die Abschlusstabellen, Torjäger, Zuschauer und Pokalsieger. Die Zuordnung nach der Relegation erfolgt über Vereinsnamen und die im jeweiligen Paket definierten Ligagrenzen.

`ScreenSeason::highscore_insert` öffnet die Ausgabe beim ersten Manager. Bei einer befristeten Karriere ohne weiteren Saisonstart dient `highscores` als Einstieg. Dort steht nur der im letzten Büro erfasste Datenstand zur Verfügung. Die Finanzkurve zeigt den ersten erfassten Kontostand, die Monatsstände des Kassenbuchs und den Stand zum Zeitpunkt der Auswertung. Spätere Prämien und Vertragsänderungen sind nicht enthalten. Die Anzeige verändert weder Spielstand noch Zufallsfolge.

## Rasen ab Build 008

In hd/pixel2/grass.rs bestimmt der Kalendermonat die Grundfarbe. März bis Mai sind frischgrün, Juni bis August wärmer, September bis November olivgrün und Dezember bis Februar kühler. Wetter und Beleuchtung kommen darüber. Die Abnutzung steigt mit der Spielminute bis zur 120. Minute. Nässe verstärkt die Spuren vor den Toren, am Elfmeterpunkt und im Mittelfeld.

Bei ki_los=auto liefert Runtime::tier_of_club die aktuelle Spielklasse des Heimteams, auch im Pokal. Die Abstufung verwendet die Ligazugehörigkeit und bleibt bei Veränderungen der Live-Tabelle stabil. Die Zahlen sind gestalterische Vorgaben in Prozent.

| Heimteam | 1 sehr schlecht | 2 | 3 | 4 | 5 | 6 sehr gut |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Bundesliga und ausländische Teams | 0 | 2 | 5 | 13 | 34 | 46 |
| 2. Liga | 2 | 6 | 15 | 26 | 31 | 20 |
| 3. Liga | 7 | 14 | 25 | 27 | 19 | 8 |
| Weitere deutsche Vereine | 15 | 23 | 27 | 22 | 10 | 3 |

Menschliche Heimteams behalten ihren gespeicherten Zustand. Neutrale Finals beginnen mit Stufe 6. Die Auslosung nutzt den festen Partiewert aus Spieltag, Paarung und Wettbewerb. Das Platzmuster bleibt bei Toren und Wiederholungen ortsfest. Die Darstellung verändert weder die Stadionwerte noch die Spielberechnung. Mit Build 007 lässt sich der bisherige Rasen vergleichen.

## HD-Spieltagsanzeige

SeasonUi::european_title erhält vor dem Spieltag dieselbe Wettbewerbsmaske wie die Simulation. Die Standardimplementierung verwendet weiterhin Title::EuropeanCup. Die HD-Anzeige wertet mit european_trophies nur die aktiven Paarungen aus. Für die Grafik gilt die Reihenfolge der Bilder 50 bis 54. Bit 0 ist die Meisterschale, Bit 1 der DFB-Pokal, Bit 2 die Champions League, Bit 3 die Conference League und Bit 4 die Europa League. Die Ankündigung verwendet vier Titel. Ligaspiel schließt Nachholspiele ein. DFB-Pokal und Europapokal zeigen die zugehörigen Trophäen. Liga und Relegation nutzen Maske 0 für eine flache Fahne mit zentriertem Text. Die Meisterschale erscheint erst beim Titelgewinn. Ohne Karte (None) bleibt die bisherige Anzeige etwa zur Winterpause erhalten. Die Relegation verwendet intern eine Europapokalzeile und muss beim Elfmeterschießen deshalb gesondert ausgeschlossen werden.

hd/match_card.rs nutzt die freigestellten Ausschnitte aus trophies.webp und zeichnet das Bild im jeweiligen Fenstermaßstab. Die Classic-Ebene bleibt beim Umschalten erhalten. Das Spiel wartet genauso lange wie bisher.

## Vom Spiel zur Szene

- crates/bmp/src/game/live_match.rs bereitet in scene_venue die Spieldaten als MatchContext auf. TORE benötigt keine neuen Felder. Bei deutschen Teams gilt die Vereinsidentität unabhängig vom Ligaplatz. Die Kapazität des menschlichen Heimvereins ist die Summe fertiger Steh- und Sitzplätze. Ab einschließlich 54.000 gilt das Vereinsprofil, der Zustand des eigenen Rasens bleibt sichtbar. KI-Heimvereine verwenden ihr Profil direkt. Fehlt es, bleibt die generische Darstellung.
- Die Zuschauerzahl stammt von der Ergebnisanzeige. Neutrale Finals haben Vorrang und werden als ausverkauft dargestellt. Wetter und KI-Zustand verwenden Spieltag und Paarung ohne Eingriff in den Zufallsgenerator der Simulation.
- hd/pixel2/atmosphere.rs ordnet 0–2 der Liga, 10 dem DFB-Pokal, 11 der Champions League, 12 der Conference League und 13 der Europa League zu. Im Relegationsmodus steht 11 für Liga. Die Wettbewerbe steuern Banden und Beleuchtung.
- goal_scene.rs und hd/pixel2/mod.rs nutzen denselben Kontext für Vorlauf und Wiedergabe. Die Darstellung arbeitet mit der vorhandenen Bildfolge und den Trikotfarben des Spiels.
- game/season.rs und game/title_scene.rs prüfen die sortierte Tabelle und entschiedene Finals. Vor Saisonende muss der Vorsprung auch unter Berücksichtigung der Nachholspiele reichen. Für das Triple zählen die Meisterschaft, der DFB-Pokal und die Champions League derselben Saison. Die ersten fünf Varianten gelten für Liga, DFB-Pokal, Conference und Europa League, zwei nur für Champions League und die achte nur für das Triple. Nur menschliche Sieger im Mod mit aktiven HD-Szenen sehen die Feier. Classic und automatischer Ablauf überspringen sie.

## Paket und Merge

Das vollständige HD-Verzeichnis mitliefern. HD/Wappen.zip enthält SVGs und einen Bitmap-Ersatz. Der Classic-Modus rastert die Wappen in kleiner Auflösung. HD/Stadien.zip folgt dem [Stadionformat](Stadionformat.md). HD/sound enthält optionale Geräusche mit Quellenangaben. Fehlen die Zusatzpakete, greifen bisherige Wappen, generische Stadien beziehungsweise bisheriger Ton. Originaldaten und Spielstände gehören ausschließlich ins lokale data-Verzeichnis.

Beim Merge die Reihenfolge der Ergebnisprüfung vor dem Zurücksetzen der Spielrunde erhalten. Den Finalentscheid in bmp-game/src/archive.rs und die Anzeige gemeinsam testen. Es gibt keine zusätzlichen Felder im Spielstand. Für die Abnahme beide Seiten, Relegation, Auswärtspartien, ausverkaufte Finals, 53.999 und 54.000 Plätze sowie Tab, N und M prüfen.

## Datenpakete im POC 2.0

[DATAFORMAT.md](DATAFORMAT.md) beschreibt den portablen Start, Classic-Import und die Zuordnung der nationalen Trophäen und Pre-Match-Farben. Das Paket wird vor den Grafik- und Spielercaches gewählt und bleibt bis zum Programmende aktiv.


### bmp-data/2 und Zuständigkeiten

- `crates/bmp/src/package` lädt das Manifest, die Darstellungsprofile und die optionalen Classic-Daten. `poc-check` validiert im eigenen Prozess. Die Auswahl erfolgt vor der ersten Verwendung der Grafik- und Daten-Caches.
- `mod2026::activate_dataset` veröffentlicht die Vereins- und Kaderdaten zusammen mit den geprüften Trikots und der Wertungsgrundlage. `scene_kits` und `euro_coeff` verwenden diese Eingaben vor dem eingebetteten Bestand. Auswahlalgorithmen, Länderindizes im Spielstand, Punktberechnung und Matchsimulation bleiben gleich.
- `package::profile` liefert Menütexte und Überschriften. Das bisherige Liga- und Pokalprofil ist eine Kompatibilitätsgrenze. Inkompatible Startplätze oder Jahre führen zum Abbruch beim Laden. Bei neuen Datensätzen die Vereins- und Verbandsreihenfolge beibehalten oder eine eigene ID verwenden.
- Regression unter Windows mit den Werkzeugen in [DATAFORMAT.md](DATAFORMAT.md). Das Testpaket ändert nur Eingabedaten. Es ist keine vollständige italienische Liga.

## POC 2.0 · Classic-Verwaltung

Das [Datenformat](DATAFORMAT.md#classic-verwalten) beschreibt bmp-assets/2 und die CLI. package/bundle.rs kapselt die Konvertierung, package/library.rs verwaltet unveränderliche ZIPs und die Auswahl in settings.ini unter [Assets]. Die Windows-Oberfläche ruft dieselben Aktionen wie poc-assets auf. list gibt JSON mit active, classicScenes und archives zurück. Bei ungültigen Archiven enthält der Eintrag valid=false und error. Die Darstellung liest die gewählte Quelle beim Start. Die Spiel- und Matchengine benötigt keine Kenntnis des Dateiformats.

## POC 2.0 · Lokalisierung

Die Windows-Verwaltung und die Paketwahl verwenden die Sprache in settings.ini unter [Start] sprache. Die Einstellungen --lang und BMP_LANG haben für den jeweiligen Start Vorrang. Die Kataloge unter data/texts ergänzen den eingebauten Bestand. Die UI-Kontexte stehen in translations/portable.pot. Bei Änderungen an den Schlüsseln auch de.pot und beide PO-Dateien aktualisieren.

match_report/localized.rs erhält die bereits gezogene Situation und die vorhandenen Fakten. Das Modul stellt keine neuen Zufallsanfragen. Das Zeitungslayout prüft die Breite der Überschrift und den Platz für vollständige Sätze. Die Funktion captions::paint verändert nur Arbeitskopien der Classic-Grafiken. Die Texte der HD-Ebene werden bei der Erstellung der Bildflächen eingesetzt.

## Szenenauswahl

Im portablen Paket bestimmt `[Assets] szenen` in settings.ini die Quelle. Die Einstellung `[Grafik] szenen` bestimmt die Darstellung. Ein Wechsel per N ist daher kein Wechsel des Archivs. Die Auswahl der importierten Bewegungen greift, wenn das aktive Classic-Archiv Szenen enthält. Sonst wird assets/General/scenes.zip verwendet.

Für die erste Wiedergabe liefert `tore::select_scene` weiterhin Variante, Nummer und Elfmeter-Status. Die Nummer und der von Paarung, Spieltag und Sitzungszähler abgeleitete Wert bestimmen den Startpunkt für die Suche unter den verbliebenen Einträgen. Die Spielsimulation liefert das Ergebnis. Die Auswahl verbraucht keine weiteren Zufallszahlen der Simulation.

| Gruppe | Standardarchiv je Ergebnis | Zusätzliche Live-Varianten der HD-Quelle |
|---|---|---|
| Normale Tore | 2.T bis 43.T | 10 |
| Normale Fehlversuche | 2.V bis 43.V | 9 |
| Elfmeter | 2 bis 5 mit TE bzw. VE | keine |
| Sonderszenen | 2.TJ bzw. 2.VJ | keine |

Maßgeblich sind die Obergrenzen in ANZAHL. Pro Sitzung gibt es sechs unabhängige Listen. Erst bei leerer Liste werden die Einträge erneut bereitgestellt. An der Grenze zweier Durchläufe wird der letzte Eintrag bei vorhandener Alternative vermieden. Bei der HD-Quelle haben möglichst andere Angriffsmuster als die letzten drei Vorrang. Die Zuordnung nach Nummer folgt dem mitgelieferten Generator und ist bei selbst bearbeiteten Bildern nur eine Annäherung. Ein Eintrag kann dadurch später drankommen, fällt aber nicht aus dem Durchlauf heraus.

Die Classic-Quelle verwendet ausschließlich die importierten Dateien. Die Steuerung gilt für den Paketstart von BMP 2.0. Der separate Legacy-Pfad behält das Verhalten aus 1.4.0. Die Auswahl wird nicht im MAN-Spielstand gespeichert.

Tests in game/scene_pool.rs prüfen fünf Durchläufe je Quelle bei konstantem Ziehungswert sowie abwechselnde Tore und Chancen in kleinen Gruppen über 120 Schritte. game/goal_scene.rs prüft den Verbrauch der ursprünglichen Zufallszahlen. Für die manuelle Abnahme nach einer Szene R oder W drücken und prüfen, dass dieselbe Szene wiederholt wird.

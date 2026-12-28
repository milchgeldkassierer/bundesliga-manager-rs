# BMP2026Eddi 2.0.0 · Handbuch

**Zweck.** Mit BMP2026Eddi bearbeitest du die Ausgangsdaten einer Karriere und die Darstellung im Spiel. Das Werkzeug ist eine eigenständige Rust-Anwendung mit eigener Oberfläche. Es bearbeitet keine MAN-Spielstände. Eine Änderung am Startkader wird daher am zuverlässigsten in einer neuen Karriere geprüft.

[Technische Schnittstelle](interface.md) · [Paketformat](../../DATAFORMAT.md) · [Review zu 2.0](../../docs/CHANGES-2.0.md)

## 1. Erster Start

1. Schließe das Spiel. Entpacke die Windows-Ausgabe in einen beschreibbaren Ordner. Lass die beiden EXE-Dateien, die SDL-Bibliothek, `data` und `assets` zusammen.
2. Starte `BMP2026Eddi.exe`. Neben dem Editor erkennt das Programm den Ordner mit `data/packages`. Alternativ lässt sich ein Spielordner mitgeben.
3. Kontrolliere den angezeigten Ordner und die Paketliste. Auch inaktive oder fehlerhafte Archive sollen hier sichtbar sein. Ein Paket, das das Startmenü ausblendet, kann also im Editor auftauchen.
4. Wähle die Sprache der Oberfläche. Die Übersetzung der Paketbeschreibung pflegst du separat. Ein Wechsel der Editorsprache übersetzt keine eigenen Vereinsnamen.
5. Lege vor der ersten Änderung eine Paketkopie an. Bei Änderungen an gemeinsamen Grafiken oder Szenen zusätzlich den betroffenen Assetordner sichern.

```powershell
.\BMP2026Eddi.exe "D:\Spiele\BMP 2.0.0 Windows"
.\BMP2026Eddi.exe --classic
```

Der zweite Aufruf öffnet direkt die Classic-Verwaltung. Dafür müssen die Programme neben der Installation liegen. Ein fremder Spielordner kann für die normale Datenbearbeitung geöffnet werden. Für den Import verwende die beiden Programme aus dem Zielordner.

## 2. Was wird wo gespeichert?

| Änderung | Ziel | Reichweite |
|---|---|---|
| Name, Beschreibung, Ligaprofil, Kader | ausgewählte .bmpdata | dieses Paket, insbesondere neue Karrieren |
| Vereinswappen, zusätzliche Köpfe, Trophäen, Stadionprofile | Einträge im Datenpaket | alle Nutzer dieses Pakets |
| HD-Oberfläche, gemeinsame Motive | assets/HD und manifest.json | alle Pakete dieser Installation |
| Eigene Torszenen | assets/General/scenes.zip | alle Pakete mit dieser Quelle |
| Importierte Grafik oder Szene | ausgewähltes lokales Classic-Archiv | alle Pakete, die dieses Archiv verwenden |
| Classic-Auswahl und Szenenquelle | settings.ini, Bereich Assets | das Spiel in diesem Ordner |
| Werkzeugpräferenzen | BMP2026Eddi.ini | nur der Editor |

Ein zusätzliches Datenpaket schützt nicht vor Änderungen an gemeinsamen Assets. Für Versuche an Grafiken und Bewegungen ist eine zweite Installation die einfachste Trennung. Das Spiel hält geladene Daten im Speicher. Starte es nach dem Speichern neu.

## 3. Praxisbeispiel · eine eigene Liga testen

1. Öffne Bundesliga 26-27. Für diese Vorlage lautet der Dateiname `bundesliga-26-27.bmpdata`, die logische ID bleibt `mod2026`. Beide Namen sind für die Vorlage reserviert.
2. Erzeuge eine Kopie mit einer freien ID, etwa `liga-test-26`, und dem Anzeigenamen „Testliga 26-27“. IDs bestehen aus maximal 40 Kleinbuchstaben a–z, Ziffern und Bindestrichen. Der Dateiname der Kopie muss `liga-test-26.bmpdata` lauten.
3. Öffne ausdrücklich die Kopie. Prüfe ID und Namen vor dem Bearbeiten. Gib eine kurze Beschreibung in DE, EN und IT ein, soweit die entsprechenden Felder vorhanden sind. Maßgeblich ist `manifest.json → description`. Die englische Fassung ist der Ersatztext. Im Startmenü bleiben pro Zeile höchstens 28 Zeichen und 197 logische Pixel.
4. Ändere einen Vereinsnamen und einen Spieler. Belasse zunächst alle Slotnummern, Ligagrößen und internationalen Zuordnungen. Speichere und öffne das Paket erneut.
5. Prüfe die Kopie mit dem Spiel. Die GUI-Anwendung kann unter Windows über PowerShell mit explizitem Warten geprüft werden.

```powershell
$check = Start-Process -FilePath .\bmp2026.exe -ArgumentList 'poc-check','liga-test-26' -Wait -PassThru -WindowStyle Hidden
$check.ExitCode
```

Der Rückgabecode 0 bestätigt den Ladevorgang. Starte anschließend das Spiel, wähle die Testliga und beginne eine Karriere. Kontrolliere Vereinsname, Wappen, Spieler, Trikots und Paarungen. Die Prüfung per Kommando beurteilt keine Textüberläufe und keine falschen Zuordnungen bei formal gültigen Daten.

## 4. Aktivierung und Karriereschutz

Das Manifest kann ein Paket deaktivieren. Daneben wird ein lokaler Marker mit der Endung `.disabled` ausgewertet. Für die Kopie ist das `liga-test-26.disabled`. Nur bei aktiviertem Manifest und fehlendem Marker ist sie spielbar. Die Paketverwaltung berücksichtigt beide Zustände. Eine Deaktivierung lässt die Karrieren liegen.

Die Zuordnung erfolgt nach ID und Slotnummer. Ein neuer Anzeigename trennt keine Spielstände. Setze bei einem neuen Land, geänderter Ligastruktur oder einer Neuverteilung der Clubs eine neue ID ein. Die Anzeige vorhandener Karrieren ist eine Warnhilfe. **Nicht** die Datei Ligaprofil.json löschen, um einen Strukturkonflikt zu umgehen. Stelle stattdessen das ursprüngliche Paket für die alte Karriere wieder her.

## 5. Vereinsdaten, Spieler und internationale Vereine

- Die 64 nationalen Vereine belegen die Slots 0–63. Die Classic-Wappennummer ist 80 plus Slot. Die Kaderliste folgt derselben Reihenfolge. Eine Umbenennung ist sicherer als das Umsortieren einzelner JSON-Arrays.
- Pro Kader sind bis zu 20 Spieler möglich. Prüfe bei jedem Wechsel Namen, Position, Werte und Zuordnung zum richtigen Kader. Für ein festes Geburtsdatum gilt JJJJ-MM-TT, beispielsweise 2001-08-23. Zulässige Fußangaben sind L, R und L+R. Optionale Werte nur setzen, wenn sie fest vorgegeben werden sollen.
- Internationale Vereine belegen die Slots 64–199. Der Editor erwartet 136 Einträge. Internationale Namen dürfen in der Spielkodierung höchstens 19 Bytes lang sein. Bei Sonderzeichen beide Ansichten prüfen.
- Verwende den Sprung vom Verein zum Wappen und zurück, um den richtigen Eintrag zu kontrollieren. Prüfe auch das Auswärtstrikot gegen eine Mannschaft mit ähnlichen Grundfarben. Ein korrektes Vereinswappen garantiert keine korrekte Trikotzuordnung.
- Verbands- und Länderindizes bestehen über mehrere Tabellen hinweg. Vor einer Neuzuordnung die internationalen Teilnehmer und die Fünfjahreswertung kontrollieren.

## 6. Wettbewerbe und Präsentationen

Das Profil der mitgelieferten Pakete hat Startjahr 2026 und Regelkennung mod2026. Es gibt genau drei Ligen mit je 18 oder 20 Vereinen. Die übrigen vier bis zehn nationalen Plätze bilden den Pool. Pro Ebene sind null bis vier direkte Absteiger möglich. Die Relegation der dritten Liga muss ausgeschaltet bleiben.

Beispiel für 20 / 18 / 20 Vereine mit sechs Poolplätzen. Bei drei direkten Absteigern in Liga 1 wechseln die Plätze 18–20 mit den ersten drei der zweiten Liga. Bei zusätzlicher Relegation trifft Platz 17 auf Platz 4. Prüfe nach einem Umbau auch die Rückrunde und den Saisonwechsel.

Für die Präsentation gehören Flagge, Farben, Überschrift und Trophäen zusammen. Das aktuelle Format trennt nationale Meisterschaft, nationalen Pokal, Champions League, Europa League und Conference League. Bei einem Wappen auf der Flagge kann `leagueTitleOffsetY` die Überschrift verlagern. `flagExtendEdges` steuert die Erweiterung für Breitbild. Das spanische Paket ist ein Beispiel. Prüfe Liga, Pokal, Relegation und die drei internationalen Motive. Für die genaue Belegung der JSON-Felder gilt das Paketformat.

## 7. Wappen, Porträts und gemeinsame Grafik

**Wappen.** Exportiere zuerst das gewählte Motiv und prüfe das Format. Für ein HD-Wappen ist SVG geeignet. Bei einem importierten indizierten Wappen werden 38 × 38 Pixel und die vorhandene Palette beibehalten. Farbabweichungen gegenüber einem Vollfarbbild sind dann möglich. Prüfe die Darstellung auf Weiß und den Abstand zum Rand.

**Manager.** Die ersten vier Porträts sind gemeinsam. Bis zu 26 zusätzliche Motive gehören unter `managers/05.webp` bis `30.webp` in das Paket. Quadratische Vorlagen mit Platz oberhalb des Kopfes verwenden. Die Bundesliga nutzt 621 × 621 Pixel. Classic verkleinert die Zusatzporträts. Prüfe daher auch den Bildausschnitt in der kleinen Auswahl.

**Grafikatlas.** Ein Atlas enthält mehrere Motive. Vor dem Austausch Ausschnitt und Zielgröße prüfen. Wenn nur eine Kachel geändert werden soll, die Austauschfunktion für die Kachel wählen. Nach dem Speichern auch die Nachbarkacheln prüfen. Bei HD-Dateien aktualisiert der Editor Dateigröße und CRC32 im Manifest. Beim Wiederherstellen müssen Datei und Manifest zusammenpassen.

## 8. Stadioneditor

1. Paket und Verein wählen. Prüfen, ob mehrere Vereine dasselbe Profil nutzen. Für eine individuelle Variante das geteilte Profil zunächst duplizieren.
2. Architektur, Tribünen, Ebenen, Farben und Rasen einzeln anpassen. Bei eigenen Tribünenbildern die Varianten `stands-0.webp` bis `stands-3.webp` des bestehenden Profils als Maßstab nehmen.
3. Die Live-Vorschau zeigt das komplette Spielfeld mit beiden Toren und der Tribüne des gewählten Profils. Prüfe Auslastung, Stadionzustand, Wetter und Flutlicht. Der Szeneneditor zeigt daraus den jeweiligen Kameraausschnitt mit Spielern. Achte auf die Grenze zwischen Rängen, Banden und Spielfeld. Kontrolliere bei Nacht besonders Kontrast und Trikots.
4. Änderungen ins Paket übernehmen und speichern. Prüfe im Spiel ein Heimspiel mit aktivierten individuellen Stadien. Beim eigenen Verein greift die Profilansicht erst ab 54.000 fertiggestellten Plätzen.
5. Die vier Finalprofile sind getrennte Ziele. Eine Änderung am Vereinsstadion ist im neutralen Finale möglicherweise nicht sichtbar. Fehlende Profile führen zur generischen Kulisse.

## 9. Szeneneditor

Öffne dein Datenpaket und die Registerkarte **Szenen**. Zum direkten Einstieg eignet sich `BMP2026Eddi.exe --scene`. Bei der Prüfung sind drei Einstellungen unabhängig voneinander.

- **Quelle** bestimmt die Bewegungsdaten. `scenes.zip` verwendet `assets/General/scenes.zip`. Classic-Szenen stammen aus dem in `settings.ini` gewählten Import. Fehlt er, bleibt diese Liste leer.
- **Darstellung** zeigt die gewählte Szene in Pixel-HD, Classic oder nebeneinander. Classic benötigt die Grafiken aus dem Classic-Import. Du kannst dieselbe Szene in beiden Ansichten prüfen.
- **Vorschau** verwendet die Mannschaften des geöffneten Pakets. Wähle Heim und Gast oder tausche sie mit ↔. Für Pixel-HD stehen das Heimstadion, die weiteren Stadien aus `Stadien.zip` und ein generisches Stadion zur Wahl. Ohne Vereinsprofil greift die generische Darstellung. Im Pokalmodus kann man das Finale simulieren. Belegung, Wetter, Licht und Stadionzustand beeinflussen nur die Vorschau.

### Einen Ballkontakt prüfen

1. Wähle eine Szene. Die Zeitleiste zeigt ein Feld pro Originalbild. Die goldene Kurve zeigt die Y-Position des Balls im Spielfeld. Blau markiert Tonereignisse, Grün erkannte Kontakte und Rot auffällige Wege zwischen zwei Bildern. Fahre für Details mit der Maus über ein Feld.
2. Klicke auf **Kontakte** oder **Sprünge**, um zur nächsten Markierung zu springen. Nach dem letzten Treffer beginnt die Suche wieder vorne. Ein Klick oder Ziehen auf der Zeitleiste pausiert. Der zuschaltbare **Filmstreifen** zeigt in Pause bis zu sieben anklickbare Pixel-HD-Bilder, auch bei Classic als Hauptansicht.
3. Aktiviere **Spuren** und klicke in der pausierten Vorschau auf eine Figur. Im Doppelbild verwende die HD-Seite. Die Ballbahn ist goldgelb, die Bahn der gewählten Figur grün. Bis zu acht Bilder je Richtung werden gezeigt. Die Zuordnung folgt dem Bewegungsmodell, da Objektplätze mit der Zeichenreihenfolge wechseln. Verliert das Modell den Spieler, wähle ihn erneut.
4. **Nachbarbilder** zeigt bei Pause die vorherige und folgende Pose halbtransparent aus der aktuellen Kameraposition. Classic verwendet Positionspunkte. Am Anfang und Ende gibt es jeweils nur einen Nachbarn.
5. Die voreingestellte Warnschwelle beträgt 12 Originalpixel pro Bild. Ein Kameraschwenk zählt nicht mit. Bei fehlendem Ball wird die Messung unterbrochen. Kontakte beruhen auf erkannten Schuss- und Kopfballbewegungen. Ein schneller Schuss kann eine Warnung auslösen. Prüfe die Stelle, bevor du etwas änderst.

### Szenenpool und Speichern

Die linke Spalte zählt gültige Dateien nach Familie (T für Tore, V für Chancen, jeweils auch E und J), Einzelbilder und unterschiedliche Ballwege. **Pool prüfen** zeigt identische Bildfolgen, laut `ANZAHL` fehlende Einträge und ungültige Dateien. Die Statistik gilt für das gesamte gewählte Archiv, unabhängig von Suchfeld und Filter. Wie oft das Spiel eine Szene tatsächlich auswählt, lässt sich daraus nicht ableiten.

Aktiviere zum Verschieben **Edit-Overlay** und ziehe die Figur in der pausierten Vorschau. Kopieren und Einfügen übernehmen das Bild, ohne Tonmarken zu verdoppeln. Einfügen und Löschen verschieben nachfolgende Tonmarken. Beim Löschen eines markierten Bilds entfällt dessen Ton. Der Editor schreibt bis zu 127 Bilder je Szene.

Benutze **Szenenarchiv speichern** vor dem Quellenwechsel oder Beenden. Prüfe nach dem Speichern die Sicherung und öffne das Archiv erneut. Die allgemeine Szenendatei gilt für alle Pakete. Die Paket-Historie deckt sie nicht ab.

## 10. Classic importieren

Im Reiter Classic den Originalordner oder BMMAIN.EXE wählen. Die drei Varianten sind Grafik mit Schriften, Grafik mit zusätzlichen Vereinsdaten und reine Vereinsdaten. Die Übernahme der Szenen ist separat wählbar. Bei einem reinen Vereinsimport bleibt die aktive Grafikauswahl erhalten. Die Konsole bietet dieselben Arbeitswege.

```powershell
.\bmp2026.exe --help
.\bmp2026.exe --import-classic "D:\Spiele\BMP\BMMAIN.EXE" --clubs --classic-scenes
```

Die Ausgabe enthält bei Erfolg JSON. Code 2 steht für einen Fehler. Die Originalinstallation bleibt Quelle. Eigene Importe, Sicherungen und Spielstände gehören nicht in weitergegebene Mod-Pakete.

## 11. Speichern und Wiederherstellung

Beim Überschreiben eines Pakets vergleicht der Editor den aktuellen Dateistand mit den beim Öffnen gelesenen Bytes. Bei Abweichung bricht er ab. Die neue Fassung wird vorbereitet, geprüft und vor dem Austausch erneut geöffnet. Eine Sicherung mit zufälligem Namensanteil und Endung `.bmpdata.bak` bleibt im Paketordner. Die Sicherung enthält die vorherige Fassung. Alte Formatstände können beim Speichern auf Format 2 angehoben werden.

| Symptom | Vorgehen |
|---|---|
| Externe Änderung erkannt | Änderungen der zweiten Anwendung sichern. Beide Fassungen getrennt behalten und die betroffene Datei neu öffnen. |
| Paket fehlt im Spiel | Dateiendung, Manifest-ID, enabled, Sperrmarker und Fehlermeldung im Editor prüfen. Spiel neu starten. |
| Alte Karriere fehlt | Ursprüngliche ID samt passendem Paket und saves-Unterordner prüfen. |
| Classic bleibt leer | Aktives Archiv und importierte Ressourcentypen prüfen. Die Wahl der Quelle allein installiert keine Grafiken. |
| Änderung betrifft mehrere Vereine | Gemeinsames Stadionprofil duplizieren oder Zuordnung korrigieren. |
| Falscher Grafikstand | Spiel neu starten und kontrollieren, ob dieselbe Installation und Quelle ausgewählt wurden. |
| Sicherung zurückspielen | Spiel und Editor schließen, aktuelle Datei separat sichern, passende .bak als ursprünglichen Dateinamen kopieren und erneut prüfen. |

Für Entwickler stehen [Build und Prüfschritte](../../docs/BUILD-2.0.md) sowie die [Schnittstellen](interface.md) bereit.

## 12. Werkstatt

Die Werkstatt verwendet das aktuell geöffnete Paket. Bei kleinen Fenstern in der linken Navigation nach unten scrollen. Die Statusleiste zeigt die Datenformatversion und die erforderliche BMP2026-Version. Die Containerrevision ist davon unabhängig. [Datenvertrag und Kompatibilität](../../DATAFORMAT.md#datenformat-und-mindestversion)

### Änderungen zurücknehmen

Die Schaltflächen unten und Strg+Z bzw. Strg+Y navigieren durch die letzten Änderungen am Paket. In einem Textfeld haben die lokalen Tastenkürzel Vorrang. Die Historie hält abhängig von der Paketgröße bis zu 20 Stände. Mit Speichern oder Paketwechsel beginnt eine neue Historie. Gemeinsame HD-Dateien, separat gespeicherte Szenen und Änderungen an Aktivierungsdateien liegen außerhalb dieser Historie.

Unter **Sicherungen** stehen die zum Paket gehörenden .bmpdata.bak-Dateien, neueste zuerst. Datei auswählen, Pfad prüfen und als Entwurf übernehmen. Erst das reguläre Speichern ersetzt den bisherigen Stand. Dabei entsteht wieder eine Sicherung.

### Vereinsprofil und Transfers

Das Profil kombiniert Wappen, schematische Pixeltrikots, Stadion, Vorjahresplatz und Kader. Classic schaltet die Wappenvorschau um. Die Flutlichtansicht setzt ein passendes Stadionprofil voraus. Der angezeigte Stärkewert ist eine Schätzung aus bekannten Marktwerten. Fehlende Alters- oder Marktwertangaben gehen nicht in den jeweiligen Durchschnitt ein.

Unter **Transfers** zwei Vereine auswählen und den Spieler in den anderen Kader ziehen. Alternativ einen Namen anklicken und im Zielkader „Hierher wechseln“ oder einen Tauschpartner mit ⇄ wählen. Bei 20 Spielern ist nur noch der Tausch möglich. Die Suche springt zum aktuellen Verein des Spielers. Mit „Vormerken“ legst du eine temporäre Transferliste an. Bis zur tatsächlichen Zuweisung behält der Spieler seinen Verein. So geht beim Speichern kein vereinsloser Spieler verloren. Anschließend die Reihenfolge der Spieler und die Torwartbesetzung kontrollieren.

### Ligaplan

Einen Verein auf eine andere Zeile ziehen, auch über Ligagrenzen hinweg. Die beiden Plätze tauschen den Verein samt Kader, Trikots, Wappen und Stadionzuordnung. Grün bezeichnet direkte Aufstiegsplätze, Gold die Relegation und Rot den direkten Abstieg. Die Reihenfolge im Pool ist keine Tabelle. Die Regeln selbst bearbeitest du weiter unter „Vereine & Ligen“. Für laufende Karrieren vorher eine Paketkopie anlegen.

### Präsentation

Die Farben und die seitliche Flaggenerweiterung liegen unter „Vereine & Ligen → Präsentation“. In der Werkstatt kannst du eine SVG-Flagge bis 512 KiB importieren und den Ligatitel vertikal verschieben. Wähle den jeweiligen Wettbewerb für den Pokalimport. Beim Meistermotiv wird der Ligapokal ersetzt. Verwende freigestellte PNG- oder WebP-Dateien im Hochformat bis 2048 Pixel Höhe. Der Editor speichert sie als einzelne WebP-Dateien in Präsentationsformat 2.

Wähle Motiv, Sprache und 4:3 oder 16:9. „Vorschau rendern“ startet den echten HD-Kartenrenderer in einer temporären Kopie. Die Titel dienen als Vorschautexte. Nach einer Änderung neu rendern. Die Vorschau zeigt eine einzelne Tafel ohne Animation.

### Prüfen

„Hinweise suchen“ prüft den Entwurf auf Auffälligkeiten wie fehlende Torwarte, mögliche Dubletten anhand von Name und Geburtstag, ähnliche Trikotfarben, fehlende Übersetzungen und generische Stadien. Über einen Vereinshinweis gelangst du zum Profil. „Paketlader prüfen“ testet zusätzlich mit der mitgelieferten bmp2026.exe. „Testspiel“ startet eine separate HD-Installation mit dem Entwurf als einzigem Paket. Beim Beenden des Testspiels wird die temporäre Installation einschließlich Testspielständen entfernt. Für Tests und Vorschaubilder müssen bmp2026.exe und SDL2.dll neben dem Editor liegen.

### CSV

1. Tabelle auswählen und in eine neue Datei exportieren. Verfügbar sind Vereine, Kader, Trikots, internationale Vereine, Verbandswerte und Vorjahrestabellen.
2. In einer Tabellenkalkulation als UTF-8 mit Semikolon öffnen. Spalten als Text importieren, damit führende Nullen in Farben und Datumswerte erhalten bleiben. Die Überschriften unverändert lassen.
3. Bestehende Datensätze anhand der nullbasierten Schlüssel `slot` und/oder `index` bearbeiten. Ausgelassene Zeilen bleiben bestehen. „Bestehende Zeilen ändern“ erstellt oder löscht keine Spieler. Für komplette Kader siehe [Kaderersatz](#vollständige-kader-per-csv). Für Wechsel die Transferansicht verwenden.
4. Dieselbe Tabelle auswählen, CSV importieren und die Zahl der Änderungen sowie die ersten 40 Feldänderungen prüfen. Übernehmen, mit dem Paketlader testen und erst dann speichern.

## 13. Paket-Assistent

Unter **Pakete** stehen zwei Wege zur Auswahl.

- **Neu ohne Vorlage** beginnt mit den im Editor eingebauten fiktiven Daten. Diese Funktion ist auch verfügbar, wenn `data/packages` leer ist oder in einer Spielinstallation mit HD-Ressourcen und Texten fehlt. Das geöffnete Paket hat keinen Einfluss auf diesen Entwurf. Die Basis enthält 64 nationale Vereine, 136 internationale Gegner, Kader, Wappen, Trikots, eine SVG-Flagge und fünf eigene Trophäen. Die Stadien sind zunächst generisch. Du kannst im Schritt **Stadion & Pokale** eigene Profile und Grafiken hinzufügen. Vergib eine eigene ID und einen Anzeigenamen.
- **Neu aus Vorlage** kopiert das geöffnete Paket, zum Beispiel „Bundesliga 26-27“. Prüfe den Vorlagennamen vor dem Start.

Erst die Installation im letzten Schritt legt die neue Paketdatei an. Die fiktive Basis erscheint nicht als eigene Liga im Startmenü. Vor dem Start ausstehende Änderungen speichern. Der Assistent hält eine unabhängige Kopie im Arbeitsspeicher. Abbrechen verwirft nach Bestätigung nur diesen Entwurf. Die CSV-Exportdateien auf der Festplatte bleiben bestehen.

1. **Paket** · Eine freie ID wie `meine-liga-26`, einen Anzeigenamen und bei Bedarf Beschreibungen in DE, EN und IT eingeben. Englisch dient als Ersatztext. Bestehende Paket-IDs, Deaktivierungsmarker und Spielstandordner sind geschützt.
2. **Ligen** · Land, Verband, Liganamen, Größe, Auf- und Abstieg und Pokal prüfen. Die drei Ligen mit je 18 oder 20 Vereinen sowie der Vereinspool belegen insgesamt 64 Plätze. Das Umschalten einer Ligagröße verändert die Grenzen zwischen den Ligen. Die Slotreihenfolge bleibt erhalten. Bei einem neuen Verband müssen auch die Verbandsliste und die internationalen Vereine passen.
3. **Daten & CSV** · Eine Tabelle auswählen, eine Vorlage exportieren und Änderungen importieren. Die Liste unten zeigt die Zuordnung der nationalen Vereinsnummern. Ein Klick öffnet den Kader. Für den kompletten Kaderersatz siehe unten.
4. **Wappen & Trikots** · Wappen nach Slot zuordnen und die Heim- und Auswärtsfarben prüfen. Hier lassen sich auch internationale Vereine und Verbände bearbeiten.
5. **Stadion & Pokale** · Stadionprofile und Finalorte bearbeiten, Flagge und Pokale ersetzen und die Vorschau kontrollieren. Die gemeinsamen Stadionbilder der Installation werden im Assistenten ausgeblendet.
6. **Abschluss** · Zusammenfassung prüfen und „Entwurf mit bmp2026.exe prüfen“ wählen. Diese Prüfung benötigt das Spiel und SDL2.dll neben dem Editor. Nach erfolgreicher Prüfung die Hinweise durchsehen und „Paket erstellen und öffnen“ anklicken. Das neue, aktive Paket liegt unter `data/packages/<id>.bmpdata`. Bei einem Wechsel zu früheren Schritten muss die Prüfung wiederholt werden.

Du kannst Bearbeitungsschritte überspringen, um die Daten der Vorlage zu behalten. Datenformat und Mindestversion übernimmt der Entwurf aus dem Paket. Fehlen sie, gelten die Standardwerte des [Datenvertrags](../../DATAFORMAT.md#datenformat-und-mindestversion). Das Spiel nach dem Erstellen neu starten.

### Vollständige Kader per CSV

Im Assistenten unter **Daten & CSV → Kader** und im normalen Editor unter **Werkstatt → CSV → squads** stehen drei Aktionen bereit.

| Aktion | Wirkung |
|---|---|
| Bestehende Zeilen ändern | Einzelne Spieler über Slot und Index ändern. Erfordert die vollständige Kopfzeile der exportierten Vorlage. Alle anderen Kaderplätze bleiben erhalten. |
| Nur enthaltene Vereine | Für jeden genannten Verein die gesamte Spielerliste ersetzen. Alle übrigen Vereine bleiben unverändert. |
| Alle 64 Vereine | Vollständiger Austausch einschließlich Pool. Fehlt ein Slot, wird die Datei abgelehnt. |

**Achtung** · Eine einzelne Spielerzeile im Ersatzmodus erzeugt einen Ein-Mann-Kader. Vor dem Übernehmen immer die Vorher-/Nachher-Zahlen und Namen prüfen. Abbrechen lässt die vorherigen Listen unverändert.

Für einen Test exportiere die Kader der Vorlage. Behalte alle Zeilen mit `slot` 0 und die Kopfzeile. Ersetze einen Namen, lösche den letzten Spieler, speichere als UTF-8 mit Semikolon und importiere mit „Nur enthaltene Vereine“. Bei der Bundesliga muss die Vorschau 20 → 19 für Slot 0 zeigen. Alle anderen Vereine bleiben erhalten.

Die [vollständige Beispiel-CSV](kader-beispiel.csv) enthält 20 fiktive Spieler für Slot 0. Zum Ausprobieren im Entwurf „Nur enthaltene Vereine“ wählen. Für Excel beim Öffnen UTF-8 und Semikolon einstellen.

Das folgende **gekürzte** Beispiel erläutert die Spalten. Als vollständiger Ersatz würde es nur drei Spieler für Slot 0 übernehmen.

```csv
slot;index;name;position;market_value_eur;birth_date;age;foot
0;0;WEBER;TW;950000;2000-09-11;;R
0;1;SCHULZ;AB;1200000;;24;L
0;2;KÖHLER;MF;2300000;2002-03-19;;L+R
```

- Für den Ersatz sind nur `slot` und `name` Pflicht. Die Spaltenreihenfolge ist frei. Verwende die englischen Überschriften exakt wie im Beispiel. Maximale Dateigröße 8.000.000 Bytes.
- `slot` ist die Vereinsnummer 0–63. Pro aufgeführtem Verein sind 1–20 Spieler erlaubt. Ein leerer Kader lässt sich durch Weglassen eines Vereins nicht erzeugen.
- Ohne die Spalte `index` gilt je Verein die Reihenfolge der Zeilen. Mit dieser Spalte muss die Nummerierung je Verein bei 0 beginnen und lückenlos und eindeutig sein. Die Reihenfolge ist für die Spielerdaten relevant.
- `name` umfasst höchstens 25 Zeichen der Spielkodierung. Die Vorschau markiert mögliche Darstellungsprobleme. Im Datenpaket bleiben die eingegebenen Sonderzeichen erhalten.
- `position` akzeptiert TW, AB, MF und ST. `foot` akzeptiert L, R und L+R. Der Marktwert ist ein nichtnegativer ganzzahliger Eurobetrag ohne Tausendertrennzeichen. Geburtsdatum im Format JJJJ-MM-TT, optional festes Alter 15–55. Ein festes Alter hat Vorrang.
- Im Ersatzmodus übernehmen leere optionale Felder keine Werte des Vorgängers. Die CSV ersetzt die Spielerobjekte vollständig. Bei veränderten Kadern entfernt der Editor die überholten Quellen- und Abrufangaben am Kader.
- Fehlerhafte Nummerierungen, unbekannte Spalten, ungültige Daten oder zu große Kader verhindern die Übernahme der gesamten Datei. Fehlende Positionsangaben sind erlaubt. Vor dem Export insbesondere den Torwart und die Reihenfolge prüfen.

## 14. Saisonwechsel

Mit **Pakete → Saisonwechsel** erstellst du aus einer gespeicherten Vorlage das Datenpaket für die folgende Spielzeit. Aus Bundesliga 26-27 wird beispielsweise Bundesliga 27-28 mit der ID `bundesliga-27-28`. Ein vorhandenes Paket oder ein Spielstandordner mit derselben ID verhindert das Anlegen. Ändere in diesem Fall die vorgeschlagene ID. Der Assistent liest keine Karrieren und überschreibt die Vorlage nicht.

### Abschlusstabellen vorbereiten

1. Öffne das Paket, in dem die Vereine zu Beginn der abgeschlossenen Saison gespielt haben. Speichere vorher offene Änderungen.
2. Prüfe jede der drei Ligen und den Pool. Die Liste beginnt in der Startreihenfolge des Pakets. Mit ↑ und ↓ verschiebst du einen Verein um einen Platz. Über das Auswahlfeld springst du direkt zum Zielrang. Im Pool kommen die gewünschten Aufsteiger nach oben.
3. Alternativ speichere die **CSV-Vorlage**. Trage die Endplätze und optional die Bilanzen ein. Importiere die vollständige Tabelle über **Abschlusstabelle einlesen**.
4. Bestätige jede Liste über **Reihenfolge geprüft**. Grün markiert direkte Aufstiegsplätze, Rot direkte Abstiegsplätze und R die Teilnehmer der Relegation.
5. Wähle unter **Relegation & Vorschau** je Paarung den Sieger. Prüfe alle vier Spalten. Nur bei einem Sieg des unterklassigen Vereins wechseln beide die Liga. Änderungen an einer Tabelle setzen betroffene Entscheidungen zurück.
6. **Saisonentwurf erstellen** übernimmt die neue Einteilung. Der Entwurf enthält die ursprünglichen Kader, Trikots, Wappen und Stadionzuordnungen der Vereine. Bei Spielern mit Geburtsdatum zählt der 1. Juli des neuen Startjahrs. Ein fest eingetragenes Alter erhöht sich um eins. Bei einem festen Wert von 55 ist vorher eine Kaderkorrektur nötig.
7. Prüfe Paketname, ID und Beschreibungen. In **Daten & CSV → Transfers** kannst du Spieler suchen, wechseln oder tauschen. Prüfe vor dem Export insbesondere die internationalen Starter und die Kader. Europapokalqualifikation, tatsächliche Transfers und neue Saisonergebnisse werden nicht simuliert.
8. Lass den Entwurf unter **Abschluss** durch das Spiel prüfen. Erst nach bestandener Prüfung kannst du ihn als eigenes Paket installieren. Wenn die Einteilung falsch ist, verwirf den Entwurf und starte mit der gespeicherten CSV erneut.

### CSV für die Abschlusstabellen

UTF-8 mit Semikolon als Trennzeichen. Eine Datei enthält alle 64 Vereine, einschließlich Pool. Die Spaltenüberschrift muss der Vorlage entsprechen.

```csv
season;slot;club;rank;wins;draws;losses;goals_for;goals_against
2026;0;FC BAYERN MÜNCHEN;1;22;6;6;80;36
```

Die Beispielzeile ist fiktiv. Die Spalten `season`, `slot` und `club` identifizieren die Ausgangssaison und den Verein. Jeder Platz `rank` wird pro Liga genau einmal vergeben. Der Rang entscheidet auch bei Punktgleichheit. Der Assistent berechnet keine Tie-Breaker.

Die letzten fünf Felder bleiben entweder gemeinsam leer oder enthalten Siege, Unentschieden, Niederlagen, Tore und Gegentore. Für 18 Vereine müssen die Spiele 34 ergeben, für 20 Vereine 38. Der Pool hat keine vorgegebene Spielzahl. Bei leeren Feldern bleiben bisherige Ergebnisse und Tore des Vereins erhalten. Diese können die Startstärke beeinflussen. Kontrolliere die angezeigte Anzahl fehlender Bilanzen.

Ein fehlerhafter Import lässt den letzten gültigen Tabellenstand unangetastet. Nutze das zur Vorlage passende CSV. Die Nummern eines Vereins ändern sich beim Saisonwechsel.

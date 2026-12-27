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
3. Die Live-Vorschau zeigt den schmalen Szenenausschnitt. Achte auf die Grenze zwischen Rängen, Banden und Spielfeld. Kontrolliere bei Nacht besonders Kontrast und Trikots.
4. Änderungen ins Paket übernehmen und speichern. Prüfe im Spiel ein Heimspiel mit aktivierten individuellen Stadien. Beim eigenen Verein greift die Profilansicht erst ab 54.000 fertiggestellten Plätzen.
5. Die vier Finalprofile sind getrennte Ziele. Eine Änderung am Vereinsstadion ist im neutralen Finale möglicherweise nicht sichtbar. Fehlende Profile führen zur generischen Kulisse.

## 9. Szeneneditor

Wähle die Quelle bewusst. Die allgemeinen Bewegungen liegen in `assets/General/scenes.zip`. Für den echten Classic-Vergleich benötigt der Editor die importierten VGA-Grafiken. Die Ansichten sind Pixel-HD, Classic + Pixel-HD und Classic. Das sind Darstellungen derselben Bewegungsdaten.

- Pausiere am Ballkontakt. Gehe je ein Einzelbild zurück und vor. Verschiebe zuerst nur ein Objekt. Prüfe danach Laufrichtung, Ballhöhe und Abstand zum Fuß in beiden Ansichten.
- Kopieren, Einfügen und Löschen beeinflussen die Länge der Szene. Der Writer erlaubt höchstens 127 Bilder je Szene. Nutze Spiegelung und Wiedergabegeschwindigkeit zum Prüfen der Bewegung.
- Achte beim Vergleich auf dieselbe Mannschaftszuordnung. Ein gespiegeltes Tor und die falsche Angriffsrichtung können im Einzelbild ähnlich wirken.
- Verwende **Szenenarchiv speichern**. Die Ablage im Datenpaket allein sichert keine gemeinsame Szenendatei. Beim Speichern wird die aktuelle Szene serialisiert und erneut geparst. Öffne das Archiv danach erneut und prüfe den letzten Frame und den Übergang zurück zur Tafel.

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

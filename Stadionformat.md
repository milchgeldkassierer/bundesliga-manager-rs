# BMP-Stadien · Format 2

Das Spiel liest `HD/Stadien.zip` einmal pro Prozess. Änderungen werden beim nächsten Start sichtbar. Im ausgelieferten Archiv gilt `unlock_capacity = 54000` für alle Vereine. Bei fehlendem Wert gelten ebenfalls 54.000 Plätze.

## Aufbau

ZIP mit Store oder Deflate, maximal 16 MiB. JSON in UTF-8 ohne BOM, höchstens 65.536 Bytes je gelesener Datei. Kein zusätzlicher Stammordner. Pfade sind relativ, mit Schrägstrichen und exakt der angegebenen Schreibweise.

- `info.json` ordnet Vereine und neutrale Finals zu.
- `venues/<venue_id>.json` enthält genau ein Stadionprofil. Die ID ist der Dateiname ohne Endung, 1 bis 48 Zeichen aus a–z, 0–9 und Bindestrich.
- `schema.json` im Archiv beschreibt beide Dokumenttypen mit JSON Schema Draft 2020-12. Für den Editor ist das Schema aus der jeweiligen vertrauenswürdigen Formatversion maßgeblich. Das Spiel prüft die Daten direkt im Rust-Lader.

Beispiel mit einem gemeinsam genutzten Stadion

```json
{
  "format": "bmp-stadiums",
  "version": 2,
  "clubs": [
    {"club_id": 24, "venue_id": "olympiastadion", "reference_capacity": 74475, "unlock_capacity": 54000}
  ],
  "finals": [
    {"competition": "dfb", "venue_id": "olympiastadion"}
  ]
}
```

Beide Listen dürfen leer sein. Jeder Schlüssel kommt pro Liste höchstens einmal vor. `club_id` ist die stabile Mod-ID 0–199. `competition` ist einer der Werte `dfb`, `champions`, `europa` und `conference`. Die positive Referenzkapazität zählt Plätze. Die optionale positive Freischaltgrenze überschreibt für Manager die reale Kapazität. Fehlend oder null übernimmt die Referenz. Die aktuelle Kapazität, die Belegung, das Wetter und die Rasenqualität gehören zur Partie. Die Auswahlregeln stehen in [interface.md](interface.md).

## Profil und Zeichenreihenfolge

Beispiel für `venues/olympiastadion.json` mit einer zusätzlichen Zierlinie

```json
{
  "name": "Olympiastadion",
  "architecture": "track",
  "seat": "215ca7",
  "accent": "d7eadf",
  "steel": "779bc0",
  "turf": 3,
  "layers": [
    {"kind":"line","x":0,"y":66,"x2":1279,"y2":66,"color":"d7eadf"}
  ]
}
```

Der Anzeigename hat 1–40 Zeichen ohne Steuerzeichen. Farben sind undurchsichtige RGB-Werte mit sechs Hexziffern ohne Raute. `seat` färbt Sitze und den Heimblock. `accent` und `steel` sind Akzent- und Konstruktionsfarben für Vorlagen mit variabler Fassade. Die vier bisherigen Finalvorlagen besitzen feste Fassadenfarben. Die Vorlagen bleiben im Renderer. Neue Profile können vorhandene Vorlagen beliebig kombinieren und ergänzen. Eine neue Grundform braucht Renderer-Unterstützung.

| architecture | Vorlage | Beispiel |
|---|---|---|
| wall | Gelbe Träger, dunkle Stehtribüne | Dortmund |
| diamond | Rautenfassade | München |
| brick | Backstein und Stahl | St. Pauli |
| track | Laufbahn und Membrandach | Berlin, DFB-Finale |
| forest | Wald und Stehplatzzaun | Union |
| silver | Silbrige Lamellen | Madrid |
| wembley | Dachbogen | Champions League |
| sevilla | Sevilla | Europa League |
| prague | Prag | Conference League |

`turf` wählt das Mähmuster. 0 steht für Längsstreifen, 1 für Karos, 2 für Querstreifen und 3 für diagonale Streifen. Die Abnutzung wird separat angewandt.

1. Der Renderer setzt Sitze und Zuschauer, dann die Architektur.
2. Die optionale Liste `layers` ergänzt bis zu 128 Elemente in Dateireihenfolge. `rect` füllt ein Rechteck, `line` zeichnet eine ein Pixel breite Linie. Beide Endpunkte zählen mit. Ursprung ist links oben im **1280 × 142** Pixel großen Tribünenbereich. X wächst nach rechts von 0 bis 1279, Y nach unten von 0 bis 141. Beide Eckpunkte müssen im Bereich liegen. Spätere Elemente überdecken frühere.
3. Beleuchtung, Banden, Spielfeld, bewegte Figuren und Wetter bleiben dynamisch. Keine lesbaren Fanbanner. Für Details bei tiefen Kamerawinkeln den unteren Tribünenbereich nutzen.

## Modulare Tribüne ab Format 2

Der Lader unterstützt auch Format 1. Das aktive Archiv enthält 64 deutsche Vereinszuordnungen, Real Madrid und vier Finals. Berlin ist doppelt zugeordnet. Die Spielstätten sind im [Stadionverzeichnis](Stadien.md) aufgeführt.

Bei `architecture` gleich `stand` enthält das Profil zusätzlich das folgende Objekt. Bei den übrigen Vorlagen entfällt es.

```json
{
  "stand": {
    "roof": "concrete",
    "front": "rail",
    "horizon": "city",
    "eave": 49,
    "span": 43,
    "posts": false
  }
}
```

| Feld | Werte |
|---|---|
| roof | wave, membrane, ring, flat, truss, saw, concrete, solar, pylon, timber, arch, sliding, cable, fold |
| front | track, octagon, rail, glass, fence, stone, stripe, mosaic, mesh |
| horizon | city, forest, ridge, closed, park, industry |
| eave | Unterkante des Dachs in Pixeln von oben, ganzzahlig 20–94. Kleinere Werte lassen mehr Ränge sichtbar. |
| span | Breite eines Dachsegments in Pixeln, ganzzahlig 24–160. Beeinflusst auch die Aufteilung der Blöcke. |
| posts | true für vertikale Stützen in den Treppengängen, sonst false |

Die Werte sind Maße im Pixelpanorama. Das Dach überdeckt obere Sitzreihen. Bei der Belegung berücksichtigt das Spiel Dachhöhe und Treppengänge. Die Front ist der Abschluss zwischen Unterrang und Banden. Das Sitzmosaik ist bei geringer Auslastung am besten sichtbar.

## Speichern und Kompatibilität

Ein Editor sollte Schema, eindeutige Schlüssel und die Existenz aller referenzierten Profile prüfen. Gemeinsam genutzte Profile vor Einzeländerungen unter neuer ID duplizieren. ZIP zunächst unter einem temporären Namen schreiben, erneut prüfen und dann ersetzen. Keine Dateien aus fremden Archiven auf die Platte entpacken. Nach Änderungen das Spiel neu starten.

Ohne lesbares Archiv, bei doppelten ZIP-Pfaden oder unbekannter Formatversion bleiben die generischen Stadien und die vier eingebauten Finalmotive verfügbar. Fehlende, fehlerhafte oder doppelt zugeordnete Einträge deaktivieren nur die betroffenen Zuordnungen. Die Versionszahl bezeichnet das Dateiformat und ist unabhängig vom Labor-Build. Inkompatible Änderungen benötigen eine neue Formatversion. Die Option `--checkclubs` im separaten Szenenlabor ist ein Regressionstest für alle 64 deutschen Vereine, Madrid und vier Finals, kein allgemeiner Validator für beliebige Vereinslisten.

# HD-Spielszenen · Schnittstelle zum Spiel

**Stand 19.12.2026 · Mod 2026 v1.3.0 und Szenenlabor Build 005**

Im Labor ist die Schnittstelle implementiert und getestet. Das Hauptspiel verwendet weiterhin seine bisherige Wiedergabe. Die unten beschriebene Anbindung gehört zum späteren Merge. Die Rust-Typen liegen in [atmosphere.rs](src/pixel2/atmosphere.rs) und [venue.rs](src/pixel2/venue.rs). `pixel2` exportiert sie innerhalb des Programms. Es gibt keine zusätzliche Datei im TORE-Ordner.

## Builds im Labor

Classic, der aktuelle Build 005 und der eingefrorene Build 004 sind die drei auswählbaren Ansichten. Die Buildnummern gelten nur für das Labor. Die Engine-Bezeichnung 1.0 bleibt der ersten Auslieferung im Spiel vorbehalten. Der Quellstand des Vorgängers liegt in src/build004. Vor dem nächsten Build den aktuellen Renderer samt seinen Abhängigkeiten als Vorgänger sichern und die Zuordnung in ui.rs sowie die Beschriftung der Exporte aktualisieren. Die INI speichert Rollen, damit „aktuell“ nach einem Update aktuell bleibt.

Beide HD-Ansichten verwenden denselben Stadionkontext und dieselbe Szenenzeit. Beide unterstützen den Torjubel.

### Titelentscheidungen in Build 005

Die Vorschau liegt in `src/ui/titles.rs`. Die Darstellung in `src/pixel2/movement/flow/title.rs` kennt weder Karriere noch Tabellenstand. Im Labor startet K die Vorschau. Die Tasten 1–8 dienen der gezielten Prüfung. S verwendet die reguläre Zufallsauswahl. V zeigt die reine Spielansicht.

Für den späteren Einbau nur ein bestätigtes, neu eingetretenes Titelereignis an die HD-Ansicht übergeben. Einmal pro Titel und Saison auslösen, vor der Ergebnispräsentation. Bei vorzeitig feststehender Meisterschaft auf die abgeschlossene Tabellenberechnung achten. Bei Gleichstand, Elfmeterschießen oder einer Entscheidung auf einem anderen Platz nur dann eine letzte Chance simulieren, wenn das zum tatsächlichen Spielverlauf passt. Das Labor geht von einem führenden Sieger aus. Die Auslösung im Hauptspiel ist offen.

- `Award { cup, triple }` erhält den bestätigten Wettbewerb. Für das Triple müssen derselbe Verein und dieselbe Saison Meisterschaft, DFB-Pokal und Champions League gewonnen haben. Das Triple hat Vorrang, auch wenn der letzte gewonnene Titel ein anderer ist. In diesem Fall den tatsächlichen Austragungsort beim Einbau gesondert übergeben. Die Laborvorschau nimmt Wembley an.
- `Show::new(venue, teams, award, winner, seed, None)` erhält Heim 0 oder Gast 1, einen separaten visuellen Seed und keine erzwungene Variante. Die internen IDs 0–4 sind für Liga, DFB, Conference und Europa, 5–6 für Champions und 7 für das Triple reserviert. Die Anzeige zählt ab 1.
- `scene_gen::scene(kind, false, seed)` erzeugt eine Chance ohne Tor. Variante 5 zeigt einen Konter des Siegers. Die übrigen sieben zeigen den Gegner. Keine TORE-Datei, Spielminute, Statistik oder Spielstandsvariable wird geschrieben.
- `Show::tick` erhält Sekunden. Beim Überschreiten von `whistle` einmal den Pfeifton auslösen. `Show::frame` gibt 728 × 384 Pixel aus. Für die spätere Spielversion die normale Audioverwaltung verwenden. Das Labor nutzt eine eigene SDL-Warteschlange und funktioniert auch ohne Audiogerät.
- Nur während `locked()` den Wechsel zu Classic verhindern. Nach Ablauf oder Abbruch Eingaben wieder freigeben. Im Labor kehrt Esc sofort zur vorherigen Szene zurück. Die Animation hat keine Classic-Entsprechung.
- `--checktitle` prüft die acht Varianten für beide Seiten und schreibt eine Übersicht und die stumme Triple-Animation unter `Screenshots/Build-005/Titel`.

### Finalstadien und Zuschauer seit Build 004

Bei einem bestätigten neutralen Pokalfinale `final_match=true` und den Wettbewerb übergeben. `Venue::arena()` wählt Berlin für DFB, Wembley für Champions League, Sevilla für Europa League und Prag für Conference League. Die Motive sind freie Pixelinterpretationen. Bei Liga oder Relegation bleibt die reguläre Architektur aktiv. Es wird keine Stadion-ID in TORE oder im Spielstand gespeichert. Die vier Motive ersetzen die Größenklasse in der Tribünengrafik. Der Zustand beeinflusst weiterhin den Rasen. Die neutrale Kapazität dient der Auslastungsberechnung.

`seating.rs` berechnet pro Tribünenseite eine feste Reihenfolge der verfügbaren Plätze. Die Belegung ist ein gerundeter Anteil der sichtbaren Sitzplätze. Beide Finalseiten sind gleich groß. Bewegte Zuschauer, Fahnen und Blitzlichter setzen besetzte Plätze voraus. `Renderer::set_venue` erneuert Belegung und Panorama. Bei bloßem Bildwechsel bleiben sie erhalten.

B pausiert die Szenenuhr und zeigt den mittleren Tribünenausschnitt beider HD-Builds ohne Spieler. Erneutes B kehrt zum aktuellen Bild zurück. F öffnet und wechselt die Finalmotive. A wechselt die Auslastung. `--checkfinal` prüft vier Motive, fünf Belegungen und beide Spielrichtungen. Die Übersichten liegen unter `Screenshots/Build-005`.

### Torjubel nach dem letzten Bild

Im Labor aktiviert `jubel=1` (Standard, Taste J) den Nachlauf bei sichtbarem HD-Build für T, TE und TJ. H springt zum Jubel. Classic hält das letzte Bild. Bei Chancen, unbekanntem letzten Bild oder reiner Classic-Ansicht entfällt der Nachlauf.

Im Spiel nur nach bestätigtem Tor aufrufen. Die reguläre Bilddauer einschließlich des letzten Bildes abwarten. Dann `Flow::celebrate(renderer, clip, motion, side, seconds, debug)` für 0 bis 0,8 Sekunden Szenenzeit verwenden. Das Labor nimmt die Seite aus der Spiegelung (0 Heim, 1 Gast). Im Spiel die bestätigte Tormannschaft in der gerenderten Zuordnung einsetzen. Bei unbekannter Mannschaft den Nachlauf auslassen. Keinen weiteren Treffer, Ton oder Simulationstakt auslösen. Kamera, Ball und TORE-Daten bleiben unverändert.

Der letzte eindeutige Kontakt auf einer bis zum Ende verfolgten Bahn dient als Schätzung für den hervorgehobenen Spieler. Ohne sichere Zuordnung jubelt die Gruppe. Diese Schätzung niemals für die Torschützenliste verwenden.

`--checkjubel` prüft den Übergang in beiden Richtungen und erzeugt eine animierte Vorschau unter `Screenshots/Build-005/Torjubel.png`. `--testbuild` prüft den Anschluss und die Wiederholbarkeit für alle Torszenen.

## Vereinbarung

**Classic** erhält wie bisher die ausgewählte Szene und den Zeitplan. Es benötigt keine Umgebungsdaten. **HD** erhält für dieselbe Szene zusätzlich eine Kopie von `MatchContext`. Der Kontext wird im Spiel am Austragungsort ermittelt. Beide Renderer verwenden dieselbe Auswahl, Spiegelung, Ereignisfolge, Ballbahn und Spielzeit. Das gilt auch für generierte Chancen und Elfmeterschießen.

Das Labor stellt fehlende Spieldaten über Bedienelemente nach. Die dort gespeicherten Werte sind persönliche Vorschauoptionen. Der Spieladapter liest dafür keine Labor-INI.

## Beispiel mit dem aktuellen Laborcode

```rust
use crate::pixel2::{MatchContext, Renderer, Weather};

let fixture = MatchContext {
    capacity: Some(14_000),
    attendance: Some(12_600),
    condition: Some(3),
    month: Some(12),
    weather: Some(Weather::Snow),
    seed: 20261218,
    ..Default::default()
};
// TickerEvent für ein Heimtor im DFB-Pokal
let scene = fixture.for_chance(10, 0, true);
let mut renderer = Renderer::at(None, scene.venue());
// Dasselbe Spiel, nächste Chance der Gäste
renderer.set_venue(fixture.for_chance(10, 1, false).venue());
```

Erwartet werden die kleinste Tribüne, gebrauchter Zustand, 90 % Auslastung, DFB-Banden, automatisches Flutlicht und ein orangefarbener Ball. `None` bei `Renderer::at` wählt die Standardtrikots des Labors. Im Spiel die bereits ermittelten zwölf Farbwerte aus `pics.colours` beibehalten. Die Laborfunktion akzeptiert an dieser Stelle optional zwei Vereinsindizes und ist kein direkter Ersatz für den Spielkonstruktor.

## Werte pro Partie

| Feld in MatchContext | Bedeutung und Verhalten bei fehlenden Angaben |
|---|---|
| `capacity: Option<u32>` | Plätze des tatsächlichen Stadions. 1–14.000, 14.001–34.000, 34.001–54.000 und darüber. Bei 0 oder unbekannter Größe dient die dritte Klasse als Vorschau. |
| `attendance: Option<u32>` | Reale Zuschauerzahl. Bei bekannter Kapazität auf ganze Prozent gerundet und auf 100 % begrenzt. `Some(0)` bedeutet leere Ränge. `None` oder fehlende Kapazität ergibt volle Ränge. |
| `condition: Option<u8>` | Rohwert aus dem Stadion. 1/2 marode, 3/4 gebraucht, 5/6 neu. Randwerte werden begrenzt. Ohne Angabe neu. |
| `competition: Option<Competition>` | Liga, Dfb, Champions, Conference oder Europa. Unbekannt ergibt Liga. Bei Chancen setzt `for_chance` den Wert aus dem Ereignis. |
| `weather: Option<Weather>` | Clear, Cloud, Rain, Snow oder Fog. Ein expliziter Wert hat Vorrang. Schnee aktiviert den orangefarbenen Ball. |
| `month: Option<u8>`, `seed: u32` | Bei fehlendem Wetter erzeugen Monat 1–12 und ein stabiler Partiewert eine saisonale Auswahl. Schnee nur Dezember bis Februar. Fehlender oder ungültiger Monat ergibt klar. Keinen Zufallswert der Simulation verbrauchen. |
| `floodlights: Option<bool>` | `None` wählt Tageslicht in der Liga und Flutlicht in allen vier Pokalen. Explizites true oder false überschreibt die Beleuchtung. Ausbaustufen von Mast und Tortafel werden ignoriert. |
| `relegation: bool` | Aus `rt.relegation_mode != 0`. Bei der Relegation nutzt das Spiel Pokalzeile 1. Diese Spiele behalten den Liga-Look und erhalten keine Finaldekoration. |
| `derby: bool`, `final_match: bool` | Standard false. Verstärken die Fanbewegung und Blitzlichter. Das Finale erhält zusätzlich eine goldene Zierleiste bei aktiven Pokalbanden. Bei neutralen Spielen die tatsächliche Spielstätte übergeben. |
| `scoring_home: Option<bool>` | Pro Torszene. Heim true, Gast false. Bei unbekannter Seite reagieren beide Blöcke. Der Jubel setzt erst bei einer erkannten Torphase ein. Eine Chance allein löst keinen Jubel aus. |

`MatchContext::venue()` liefert die abgeleiteten Darstellungswerte. Die optionalen Schalter `Venue.fans`, `staff`, `effects` und `branding` sind standardmäßig aktiv. Sie steuern Zuschaueranimation, Personal, Rotation und Netzreaktion sowie Pokalwerbung. Nach dem Auflösen des Kontexts können sie je nach HD-Einstellung überschrieben werden.

## Zuordnung aus Mod 2026

Für **Chance oder Tor** (TickerEvent.kind 0 oder 1) gilt `fixture.for_chance(e.comp, e.side, e.kind == EVENT_GOAL)`. Das Ergebnis ist eine neue Kopie. `e.side` bleibt 0 für Heim und 1 für Gast, auch bei gespiegelter Kamera. Keine Karten- oder Verletzungsereignisse übergeben. Bei diesen haben die Felder eine andere Bedeutung.

| TickerEvent.comp | Wettbewerb | Labor-INI wettbewerb |
|---|---|---|
| 0, 1, 2 | Liga | 0 |
| 10 | DFB-Pokal | 4 |
| 11 mit Relegation | Liga | 0 |
| 11 ohne Relegation | Champions League | 1 |
| 12 | Conference League | 3 |
| 13 | Europa League | 2 |

`manager_or_kind` gruppiert alle europäischen Wettbewerbe zusammen. Darum wird `comp` ausgewertet. Für die rohe Pokalzeile aus `LiveMatch.row` erst im bestätigten Pokalmodus 10 addieren. Der alte INI-Wert `international=1` bleibt als Champions League lesbar.

## Einbaupunkte im Hauptspiel

Die folgenden Pfade beginnen im Repository-Stamm von v1.3.0.

1. In `crates/bmp-game/src/season.rs` bei `ticker_chance` liegen das Ereignis und die Laufzeitdaten gemeinsam vor. Der heutige Aufruf von `SeasonUi::goal_scene` übergibt den Wettbewerb noch nicht. Einen neutralen Datenwert über die UI-Grenze weiterreichen und alle Implementierungen sowie Test-Doubles berücksichtigen. Keine Abhängigkeit von bmp-game auf den Grafikcode einführen.
2. Für die Zuschauer dieselbe Berechnung wie in `crates/bmp/src/game/live_match.rs` bei `match_draw_live_screen_slots` gemeinsam nutzen. Dort wird bei `spectators > 200_000` die Markierung abgezogen. Eine als unbekannt angezeigte Auswärtszahl als `None` weitergeben. Bei KI-Heimspielen die vorhandenen Helfer `home_crowd` und `stadium_capacity` berücksichtigen. Beim Heimmanager Sitz- und Stehplätze aus `stadium[0][0]` und `[1][0]` summieren und Zustand aus `[5][0]` lesen. Negative Werte vor der Umwandlung abfangen. Keinesfalls das Stadion des Gastmanagers als Ersatz verwenden.
3. Ab 1.3.0 erkennt `bmp_game::cups::mod_neutral_final(state, rt, cup)` ein neutrales Finale für eine gültige Pokalzeile 0 bis 3. Bei diesen Spielen setzt `bmp-game/src/season.rs` die Zuschauerzahl auf 76.000. Dafür das neutrale Stadion und die tatsächliche Belegung einsetzen. Bei fehlender Kapazität kann hier die feste Zuschauerzahl als Mindestkapazität dienen.

   In `crates/bmp/src/game/season.rs` den Kontext pro Spiel auflösen. Bei parallelen Partien nach Spieltag, Wettbewerb und Paarung trennen. Den Wetter-Seed aus stabilen Partiedaten ableiten. Szenenzähler, Bildnummer und Wiedergaberichtung dürfen das Wetter nicht ändern.
4. Über `game/goal_scene.rs` an `hd::pixel2::Playback::new` weiterreichen. Die bestehende Auswahl, `mirror_scene`, Torwartzuordnung und Trikotfarben beibehalten. Dieselbe Umgebung vor dem ersten Bild in `host.hd.show_midfield` und `hd::pixel2::midfield` verwenden. Der Anfang darf keine andere Stadionansicht zeigen.
5. Bei Wiederholung, Pause und Umschaltung mit Tab, N oder M bleiben Zeitposition und Kontext erhalten. In Classic den HD-Kontext ignorieren. Bei erneutem HD-Aufruf denselben Kontext verwenden. Beim nächsten Spiel den Hintergrund neu erzeugen, falls Stadion, Wetter, Wettbewerb, Belegung oder Farben wechseln.

## Abnahme

- `cargo test` im Labor prüft u. a. Wettbewerbe, Heim und Gast, Kapazitätsgrenzen, Ersatzwerte und Wettervorrang. Die Windows-Buildumgebung steht in Anleitung.txt.
- `Spielszenen-Debug.exe --checkstadium --data "Pfad zum data-Ordner"` prüft 60 Stadionkombinationen. Sechs zusätzliche Vorschauen prüfen wiederholbares Zeichnen und dasselbe Classic-Bild bei wechselndem Kontext. Ergebnisse unter Screenshots/Stadien.
- `--testbuild` prüft die Szenenbewegung beider Richtungen separat. Es gibt keinen Volltest aller Wetterkombinationen mit jeder Szene.
- Nach dem Merge im Hauptspiel zusätzlich einen parallelen Liga- und Pokalspieltag, einen Auswärtstermin, eine generierte Chance, Wiederholung, Elfmeterschießen und Grafikwechsel prüfen. Diese Integration ist im Labor nicht ausführbar.

# Changelog

## 1.5.0 · In Entwicklung

Basis ist das Release v1.4.0 (8f3d1f39). Die Änderungen gelten für Mod 2026.

### HD-Spieltagsanzeige

- Liga, Nachholspiele und Relegation zeigen zentrierten Text auf Schwarz-Rot-Gold ohne Lichteffekt. Die Meisterschale erscheint erst beim Titelgewinn. DFB-Pokal und Europapokale erhalten eigene Farben und die großen vorhandenen Trophäen, auch bei Elfmeterschießen und Titelgewinn.
- Bei parallelen europäischen Spielen werden die Wettbewerbe der aktiven Manager zusammen angezeigt. Ohne beteiligte Manager erscheinen alle angesetzten Europapokale.
- Vier HD-Ankündigungen für Ligaspiel, DFB-Pokal, Europapokal und Relegation. Nachholspiele zählen zur Liga. Unter den europäischen Trophäen steht auch bei nur einem Wettbewerb „Europapokal“. Die Relegation zeigt Schwarz-Rot-Gold ohne Trophäe.
- Winterpause, Saisonende und Classic bleiben unverändert.

### Build 008 · Rasen

- Jahreszeit und Platzqualität bestimmen die Farbe und sichtbare Abnutzung in Pixel-HD. Regen und Schnee verstärken die Spuren mit zunehmender Spielzeit.
- Bei KI-Heimspielen steigt die Wahrscheinlichkeit für einen schlechten Rasen mit tieferer Spielklasse. Die neue Voreinstellung ist `ki_los=auto`. Die Optionen 0 und 1 bleiben verfügbar.
- Eigene Plätze behalten ihren Zustand. Classic, Spielberechnung und Spielstände bleiben unverändert.

### Wappen und Stadionton

- Optionales HD/Wappen.zip mit 199 SVG-Wappen und einem PNG. Classic verwendet eine heruntergerechnete Fassung. Ohne Archiv bleiben die bisherigen Wappen verfügbar.
- HD/sound ergänzt die Spielgeräusche um Zuschauer, Torschüsse, Kopfbälle und Reaktionen mit mehreren Varianten. Quellen und Bearbeitungen stehen in HD/sound/Quellen.txt. Die Titelmusik bleibt unverändert.

### Pixel-HD im Spiel

- Die Szenen nutzen den aktuellen Renderer mit acht Funktionsstufen. Build 008 ist voreingestellt. Ältere Stufen sind für Vergleiche gedacht.
- Spielpaarung, Trikots, Zuschauerzahl, Platzqualität, Wettbewerb und Heimverein steuern die Darstellung. Wetter, Flutlicht, Fanblöcke, Personal, Banden und Jubel ergänzen die Szenen.
- 64 deutsche Vereine und Real Madrid haben Stadionprofile. Beim eigenen Verein schaltet das Profil ab 54.000 fertiggestellten Plätzen frei. Vier neutrale Finalstadien haben Vorrang.
- Acht Titelfeiern für Meisterschaft, Pokale und Triple verwenden die tatsächlichen Ergebnisse. Die Szenen ändern weder Spielstände noch die Simulation.

[Anbindung und Einstellungen](interface.md) · [Stadien](Stadien.md) · [Archivformat](Stadionformat.md)

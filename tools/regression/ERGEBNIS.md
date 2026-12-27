# Vergleich vom 21.12.2026 · Mod 2026 unter Windows

**16 von 16 Prüfungen bestanden.** Die Referenz basiert auf v1.4.0 (8f3d1f39). Der POC basiert auf mod_Wey (89425f8d) einschließlich lokaler Änderungen. Der SHA-256-Wert des Quellverzeichnisses laut Dateiliste ist `3961377A9C23A0AFD82E92562AFF199A10F5076B85811360A32BF5BCC2B4B140`. Die Versionsnummer im Cargo-Manifest des POC lautet weiterhin 1.5.0.

## Hauptergebnis

Jedes Paar spielte 2026/27 bis einschließlich 2030/31. Die drei Startwerte pro Managerzahl erzeugten unterschiedliche Karrieren. Für jedes Paar waren die strukturierten Vergleiche und alle serialisierten MAN-Zustände identisch.

| Lauf | Manager | Startzeiten | Saisonpaare | Zustände | Ergebnisanzeigen | Unterschiede |
|---|---:|---|---:|---:|---:|---:|
| M1-S0 | 1 | 45817 / 45841 | 5 | 693 | 345 | 0 |
| M1-S1 | 1 | 45818 / 45842 | 5 | 693 | 345 | 0 |
| M1-S2 | 1 | 45819 / 45843 | 5 | 693 | 345 | 0 |
| M2-S0 | 2 | 45817 / 45841 | 5 | 1036 | 346 | 0 |
| M2-S1 | 2 | 45818 / 45842 | 5 | 1039 | 347 | 0 |
| M2-S2 | 2 | 45819 / 45843 | 5 | 1033 | 345 | 0 |
| Gesamt | | | 30 | 5187 | 2073 | 0 |

Die 90 Abschlusstabellen je Version enthielten jeweils 18, 18 und 20 Vereine mit 34, 34 und 38 Spielen. Alle 422 archivierten Transfers je Version sowie die nationalen und europäischen Pokalergebnisse stimmten überein. Die Anzahl der Ergebnisanzeigen bezeichnet Aufrufe der UI-Schnittstelle, keine Anzahl einzelner Spiele.

## Zusatzprüfungen

- Der wiederholte POC-Lauf M1-S0 stimmte an allen 693 Prüfpunkten überein.
- Je ein 1.4.0-Zwischenstand mit einem und zwei Managern ließ sich in beiden Versionen bis zum Saisonende weiterspielen. Die 111 und 164 Zustandspaare waren jeweils identisch.
- Beide Klickskripte erzeugten einen gültigen Spielstand für 2027/28. Im HD-Paket ohne Classic gelang der Start samt Speichern in Deutsch, Englisch und Italienisch.
- Der Classic-Import erzeugte ein lesbares Grafikarchiv und ein spielbares Datenpaket. Eine Saison mit importierten Vereinen, ein gerendertes Ersatzstadion und getrennte Spielstände unter gleichem Dateinamen wurden geprüft.
- Der separate Negativtest erkannte zwei gezielte Abweichungen und meldete das erste falsche Tabellenfeld. Identisch abgebrochene Protokolle galten als unvollständig. Abweichende und abgeschnittene Binärdaten wurden erkannt.

Der erste Berichtsentwurf ordnete Archivnummern irrtümlich den Vereinen der Startdatei zu. Die Endfassung löst Namen über das Saisonarchiv auf. Der anschließende Lauf bestätigte das Ergebnis. Im Vergleich traten keine ungeklärten Unterschiede auf.

Die Aussage gilt für die getesteten Eingaben, die automatisierten Entscheidungen und den Windows-Build. Andere Bedienwege, grafische Details, die sprachliche Qualität und Linux wurden damit nicht abgenommen. Die [Anleitung](README.md) beschreibt den Wiederholungslauf und das Protokollformat.
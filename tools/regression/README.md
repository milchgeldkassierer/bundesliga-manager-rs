# BMP-QA · Mod 2026

**BMP-QA.exe** startet per Doppelklick und öffnet anschließend den lokalen Bericht. Ohne Browser mit `BMP-QA.exe --no-open` ausführen. Die EXE braucht den mitgelieferten Ordner `bin`. Die beiden Testprogramme darin enthalten den beim Build erfassten Quellstand. Nach Codeänderungen neu bauen. Ein Austausch der normalen Spiel-EXE aktualisiert die Tests nicht.

## Eingaben und Ergebnisse

Die folgenden Eingaben liegen relativ zum übergeordneten Ordner von BMP-QA. Alternativ die angegebenen Umgebungsvariablen mit absoluten Pfaden setzen.

| Quelle | Standard | Variable |
|---|---|---|
| 1.4.0 mit Mod 2026 | `BMP Mod 2026 Windows 1.4.0 HD/data` | `BMP_QA_REF` |
| POC mit SDL2.dll, data, assets/HD und assets/General | `BMP 2.0 POC` | `BMP_QA_POC` |
| Lokaler DOS-Ordner für den Classic-Import | `Versionen/Bundesliga_Manager_Professional` | `BMP_QA_DOS` |

Jeder Lauf erzeugt einen neuen Ordner `QA-<Unixzeit>`. Der Ordner enthält index.html, report.json, Bildschirmaufnahmen, Zwischenstände und Detailarchive. Alle Testkarrieren und Importe laufen in eigenen Verzeichnissen. Vorhandene Spielstände werden weder kopiert noch überschrieben. Die Originaldaten werden lokal benötigt. Testdateien, Screenshots und die erzeugten Spieldaten nicht ins Repository übernehmen.

Exitcodes sind 0 für alle Prüfungen bestanden, 1 für Abweichungen oder unvollständige Prüfungen und 2 für einen Start- oder Infrastrukturfehler. Fehlt eine erforderliche Installation, gibt es keinen erfolgreichen Vergleich mit künstlichen Ersatzdaten.

## Was wird verglichen?

- Je ein und zwei Manager, Auswahlplätze 2 bzw. 2 und 20, Stufe 2 im Endlosspiel. Je drei Zeitpaare ab 45817 / 45841, beide Werte um den Laufindex 0 bis 2 erhöht. Fünf aufeinanderfolgende Saisons ab 2026/27. Der Zufallsstrom läuft über den Jahreswechsel weiter.
- Beide Programme nutzen dieselbe automatisierte Bedienung aus den Saisontests. Sie bestätigen Vertragsverlängerungen und überspringen die Darstellung der Auslosungen. Kein manuell gesteuerter Transfer, kein Wechsel der Taktik. Die Simulation behält ihre regulären Entscheidungen und Regeln.
- Die Referenz liest MANA.DAT, der POC aktiviert bundesliga-26-27.bmpdata (ID mod2026) mit dem Paketlader. Der Vergleich beginnt mit den Ausgangskadern und dem initialen Zustand. An den Ergebnisanzeigen, Büroterminen und Saisonenden prüft er Tabellen, Ligazugehörigkeit, Pokale, Manager, Kader, Verträge und Spielstandbytes. Die Zufallswerte werden dort erfasst, wo die Schnittstelle sie bereitstellt. Das Archiv liefert die vollständigen Abschlusstabellen, Pokalrunden und Transfers. Vereinsnamen im Archiv werden über dessen eigene Nummerierung aufgelöst.
- Die Wiederholung prüft M1-S0 im POC nochmals vollständig. Die Ladetests lesen die von der Referenz erzeugten MAN-Dateien um Spieltag 10 in beiden Ständen ein und vergleichen die Fortsetzung mit demselben Neustart-Zufallswert bis Saisonende. Die Datei enthält keinen vollständigen Prozesszustand. Die Fortsetzung wird deshalb zwischen den Versionen verglichen.
- Die Klickskripte müssen in beiden Versionen einen lesbaren Spielstand der zweiten Saison erreichen. Der POC benötigt wegen anderer Szenendauer eine kürzere Klickfolge. Die Sprachtests prüfen drei verschiedene Optionsbilder und je einen gültigen neuen Spielstand. Classic-Import, generisches Stadion und getrennte Spielstände werden anschließend nur im POC geprüft. Die Skripte ersetzen keine visuelle Prüfung der HD-Überlagerungen, keinen Test des nativen Dateidialogs und kein Sprachlektorat.

## Diagnose

Im JSON stehen Prüfpunkte, erste Abweichung, Saison, Tag und Feldpfad mit den beiden Werten. Ein reiner Binärunterschied erfordert eine Prüfung. Unter `M1-S0-ref` und `M1-S0-poc` liegen zum Beispiel die beiden Detailarchive des ersten Laufes.

- `trace.jsonl` enthält je Zeile ein Ereignis. Die Ereignisse data, archive_names, archive und summary haben keinen eigenen MAN-Block.
- `states.xor` enthält für alle übrigen Ereignisse eine 32-Bit-Länge in Little Endian und so viele Bytes Differenz zum vorigen Spielstand. Jedes Byte per XOR mit dem vorigen rekonstruierten Byte verknüpfen, fehlende Vorgänger als Null behandeln. Vor dem Packen werden die Rohbytes direkt verglichen.
- `mid.MAN` ist der unkomprimierte Zwischenstand. Der Bericht weist Referenzergebnisse aus. Ein abgebrochener Lauf gilt auch dann als unvollständig, wenn beide Seiten gleich früh enden.

## Build unter Windows

PowerShell 7, Git, tar, Rust mit MSVC, Windows SDK und SDL2.lib wie beim Spielbuild verwenden. Im Repository ausführen.

```powershell
./tools/regression/build.ps1 -Out D:/OpenBMP/BMP-QA -Work D:/OpenBMP/Entwicklung/BMP-QA-Build
```

Der Build erzeugt zwei neue Quellkopien im Arbeitsordner. Die Referenz stammt aus Commit `8f3d1f3924892a706c91927c481531782624ed46` von v1.4.0. Der POC enthält auch lokale, nicht ignorierte neue Quelldateien. `sources.txt` im jeweiligen Buildordner protokolliert die SHA-256-Werte. Die Anpassungen der Testoberfläche werden ausschließlich in den Kopien vorgenommen. `-RunnerOnly` erneuert nur das Auswertungsprogramm für die letzte Kopie.

Der Negativtest des Vergleichers lässt sich nach dem Build im Unterordner `poc` der erzeugten Quellkopie mit `cargo test --locked --release -p bmp --bin regression` starten. Er prüft abweichende Werte, unvollständige Läufe, abweichende und abgeschnittene Binärdaten sowie die Differenzkodierung.

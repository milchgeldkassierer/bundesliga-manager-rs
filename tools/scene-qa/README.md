# BMP Szenenlabor für Windows

Die eigenständige QA-Anwendung zeigt denselben Spielzug in **Classic**, **Pixel-HD**, **Handgezeichnet** und **Retro-2,5D**. Der Test verändert weder das Hauptspiel noch Spielstände. Die Wiedergabe ist stumm.

## Vier Grafikstile im Vergleich

Alle vier Bilder zeigen den ersten Frame der Szene `2.VE` mit identischer Kamera und denselben Trikotfarben. Klick auf ein Bild für die volle Auflösung von 2184 × 1152 Pixeln.

**1 · Classic** | **2 · Pixel-HD**
:---: | :---:
[![Classic mit dem Originalspielfeld und den ursprünglichen Spielerfiguren](vergleich/classic.webp)](vergleich/classic.webp) | [![Pixel-HD mit verfeinerten Pixelgrafiken und Tornetz](vergleich/pixel-hd.webp)](vergleich/pixel-hd.webp)
**3 · Handgezeichnet** | **4 · Retro-2,5D**
[![Handgezeichnete Figuren und Spielfeld mit klaren Konturen](vergleich/handgezeichnet.webp)](vergleich/handgezeichnet.webp) | [![Retro-2,5D mit beleuchteten Figuren und Schlagschatten](vergleich/retro-25d.webp)](vergleich/retro-25d.webp)

<details>
<summary>Zweite Szene ansehen · Torschuss auf das rechte Tor</summary>

[![Szene 2.T mit Ball am Tor in allen vier Grafikstilen](vergleich/torschuss.webp)](vergleich/torschuss.webp)

</details>

### Feldspieler und Torhüter im Detail

Pixel-HD ergänzt Gesichter, Trikotdetails und Stutzen. Torhüter tragen lange Ärmel und Handschuhe.

![Feldspieler und Torhüter in Classic und Pixel-HD](Posen-1-2.png)

![Feldspieler und Torhüter in Variante 3 und 4](Posen-3-4.png)

## Bauen und starten

Das Szenenlabor hat einen eigenen Cargo-Workspace. Der normale Spielbuild bleibt unverändert. Zum Bauen brauchst du den vollständigen Branch `HD`, weil das Werkzeug Rust-Bibliotheken, die SDL2-Importbibliothek und die Schrift aus dem Repository verwendet.

### Voraussetzungen

- Windows x64, Git und PowerShell 7
- Visual Studio oder Build Tools mit C++-Buildtools für x64 und Windows SDK
- Rust mit Cargo für `x86_64-pc-windows-msvc` (getestet mit Rust 1.91.1)
- Ein lokaler Ordner mit `SDL2.dll` (x64) und eigenen Spieldaten in `data`, einschließlich `data\PIC` und `data\TORE`. Eine fertige `bmp.exe` ist dafür nicht erforderlich.

### Build

Öffne eine x64 Developer PowerShell für Visual Studio. Für einen frischen Checkout führe diese Befehle aus. Wenn du bereits im Stammverzeichnis des aktuellen HD-Branches bist, überspringe diesen Schritt.

```powershell
git clone --branch HD --single-branch https://github.com/milchgeldkassierer/bundesliga-manager-rs.git
Set-Location bundesliga-manager-rs
```

Setze `-Game` auf den Ordner, der die DLL und den Unterordner `data` enthält. Das Beispiel verwendet die [HD-Installation](../../HD.md). Bei einem anderen Speicherort ersetze `./out/BMP-HD` beispielsweise durch `"D:\Spiele\BMP HD"`.

```powershell
./tools/scene-qa/Build.ps1 -Game ./out/BMP-HD
./out/Spielszenen/Spielszenen-Debug.exe
```

Beim ersten Build lädt Cargo die benötigten Pakete. Das Skript legt die EXE mit DLL, Schrift, zwölf WebP-Dateien, Lizenzen und Anleitung in `out/Spielszenen` ab. Die Spieldaten bleiben am bisherigen Speicherort. Der erste Build merkt sich ihren Pfad in `Einstellungen.ini`. Über **Daten …** kannst du ihn später ändern.

## Vergleichen

- **V** wechselt zwischen vier, zwei und einer Ansicht. **1–4** wählen den Stil.
- **Leertaste** pausiert. **Links/Rechts** schaltet Einzelbilder weiter oder zurück. **Oben/Unten** wechselt die Szene.
- **I** interpoliert Kamera und eindeutig zuordenbare Bewegungen in HD. **M** spiegelt den Angriff.
- **F12** exportiert Einzelbilder und einen 4K-Vergleich. Weitere Funktionen stehen in der [Anleitung](Anleitung.txt).

## Prüfung und Grafiken

`-Test` prüft die Oberfläche, startet das SDL-Fenster verdeckt und rendert alle lokal verfügbaren Szenen in vier Darstellungen. Prüfbericht und Screenshots liegen im Ausgabeordner. Die Zahl der Szenen hängt von den installierten Daten ab.

`-Regenerate` erzeugt die Grafiken im Ausgabeordner neu. Pixel-HD zeichnet die einzelnen Posen mit einer begrenzten Farbpalette auf ein Raster von 48 × 44 Pixeln. Variante 4 berechnet die Beleuchtung für die einzelnen Körperteile und projiziert die Schatten jeder Pose auf den Rasen. Für die Wiedergabe genügen die vorberechneten WebP-Dateien.

`-Destination` setzt einen anderen Ausgabeordner. Das Werkzeug hat einen eigenen Cargo-Workspace und wird separat von `bmp` gebaut.

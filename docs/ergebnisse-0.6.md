# Theo 0.6 · Geprüfte Detailstufen

Die [Abnahme](plan-0.6-1.0.md) verwendet den vollständigen Handwagen, zwei kleinere Stufen und mehrere Gegenproben. [Aufruf und Ausgabeformat](game.md) beschreiben `theo game`. Gemessen wurde lokal unter Windows mit Ryzen 9 7950X und Rust 1.100.1 im Release-Profil. Der Funktionsumfang von 0.6 ist ein geprüfter Export aus Theo-Modellen. Das Bewegen von Achsen, passgenaue Physik und das Einlesen beliebiger Blender-Dateien sind eigene Aufgaben.

## Wagen mit Materialien

| Stufe | Dreiecke | Größter Konturfehler | Größte Volumenänderung eines Teils | Geometriepuffer | GLB |
| --- | ---: | ---: | ---: | ---: | ---: |
| 0 | 7.524 | 0 % | 0 % | 263.528 B | 896.092 B |
| 1 | 5.000 | 0,019 % | 0,202 % | 206.080 B | 839.772 B |
| 2 | 2.000 | 1,341 % | 5,231 % | 111.432 B | 743.784 B |

Jede Stufe hat 106 Teile. Die kleinste hat 73,4 % weniger Dreiecke und belegt rund 17 % weniger Dateispeicher. In jeder Datei liegen die vollständigen Bilder. Bei 512 × 512 Pixeln betrug die größte Abweichung 423 Pixel bei 31.547 Pixeln Vereinigungsfläche. [Messwerte und Prüfsummen](../benchmarks/v06-pc/cart.json) enthalten auch die drei übrigen Ansichten. Die vier Boxen entsprechen 48 Dreiecken. Der Importtest in einem eigenen Godot-4.8-Projekt prüfte alle Stufen, Abstandsschwellen bei 8 und 25 m und alle Boxen. Der [Khronos-Prüfer](../benchmarks/v06-pc/assets.json) meldete bei zehn GLBs keine Fehler oder Warnungen.

Eine [gesonderte Messung](../benchmarks/v06-pc/peak.json) mit Texturen, Kollision und Godot-Dateien ergab 499 ms innerhalb des Befehls und 18.694.144 Byte beobachteten maximalen Arbeitssatz. PowerShell 7 fragte dazu `PeakWorkingSet64` mit [working_set.ps1](../tools/measure/working_set.ps1) ab. Die letzten Zuweisungen können nach der letzten Stichprobe erfolgt sein. Der Wert umfasst den Prozess, keine späteren Speicherbelegungen der Engine.

## Gegenprobe mit Blender 5.3.0

Beide erzeugen dieselben Dreieckszahlen. Blender liest ein unvereinfachtes Geometrie-GLB und erhält pro Teil die tatsächlich von Theo gewählte Zahl. Ein Skript setzt Decimate im Collapse-Modus an, exportiert, lädt beide Ergebnisse in Blender und vergleicht mittels BVH die Treffer aus vier identischen orthografischen Kameras. Die Auflösung beträgt 512 × 512. Diese [Messreihe](../benchmarks/v06-pc/decimate.json) verzichtet auf Texturen und Kollisionsformen. Die Geometrie startet bei Blender mit gerundeten Koordinaten und bei Theo mit den nativen Formeln.

| Objekt und Limit | Theo, größter Silhouettenfehler | Blender, größter Silhouettenfehler | Theo, größte Volumenabweichung | Blender, größte Volumenabweichung |
| --- | ---: | ---: | ---: | ---: |
| Wagen 5.000 | 0,019 % | 0,017 % | 0,571 % | 4,531 % |
| Wagen 2.000 | 1,341 % | 1,422 % | 5,226 % | 35,132 % |
| Kugel 240 | 1,389 % | 1,202 % | 0,066 % | 1,600 % |
| Rohr 160 | 6,897 % | 9,171 % | < 0,001 % | 2,983 % |

Bei 2.000 Dreiecken verschob sich in Blender eine Begrenzungsfläche um bis zu 10,63 mm. Bei Theo blieben die Teilgrenzen in diesem Test erhalten. Die Maxima betreffen jeweils ein einzelnes Teil. Rundung und die unabhängige Volumenrechnung beim erneuten Import erklären kleine Differenzen gegenüber dem Manifest.

**Zeitaufwand.** Jeweils ein erster Lauf und fünf weitere. Die Mediane für den Wagen liegen bei 23,70 ms für Referenzbilder samt Planung und 4,82 ms für Auswahl, Anpassung und Prüfung beider Stufen in Theo. Insgesamt 98,84 ms einschließlich Modellbau, erneuter Bildtests und drei GLB-Ausgaben. In einem bereits laufenden Blender lagen die Mediane für Anlegen und Auswerten der Modifikatoren bei 5,59 und 6,33 ms je Stufe. Diese Zeiten lassen die vorherige Zuteilung der Teilbudgets, den Import, den Export und die Bildprüfung aus. Der [getrennt gemessene Prozessstart](../benchmarks/v06-pc/startup.json) lag bei 10,6 ms für `theo --version` und 1.311 ms für einen leeren Blender-Hintergrundprozess. Der Dateicache wurde nicht geleert. Die unterschiedlichen Arbeitsumfänge erlauben keine allgemeine Rangfolge.

**Grenzen.** Das 120-Dreiecke-Ziel für ein sehr dünnes Rohr und das 64-Dreiecke-Ziel für die Kugel überschritten die 8-%-Grenze in einer Gegenprobe bei 256 Pixeln. `--best` bewahrt solche gültigen Netze mit Fehlerstatus 4 auf. In einem stark reduzierten Formvorschlag mit Selbstüberschneidung griff die Netzprüfung. Der Automatismus kann keine mechanische Passung garantieren.

**Regressionen.** 242 Rust-Tests im Release-Profil, 684 Vergleichsfälle mit 0.5.0, 32 Bild- und Materialvergleiche und alle 96 bekannten Agentenfälle bestanden. Dazu kommen [MCP und Protokoll](../benchmarks/v06-pc/checks.json) sowie die [alternierenden Laufzeiten](../benchmarks/v06-pc/speed.json) der 16 bisherigen Befehlsvarianten. Zeitdaten sind lokale Stichproben.

# Theo 0.9 · Instanzen und größere Szenen

Die [Anleitung](world.md) erklärt die gemeinsame Geometrie, die Darstellung mit der eingebauten CPU-Vorschau und die beiden statischen GLBs. Die [Rohmessungen](../benchmarks/v09-pc/worlds.json) enthalten die Zahlen und die Dateiprüfsummen für drei vollständige Aufträge.

## Fichtenhain

Jede Kiefer besitzt 1.312 Dreiecke und zwei weitere Stufen mit 800 und 480 Dreiecken. Der Test verwendet dasselbe Modell, dieselben Abstände und dasselbe Gebiet. Nur die Zahl der Bäume ändert sich. Die Tabelle zeigt den gesamten neuen Prozess mit Export, drei GLBs, Platzierungsdaten, Metadaten und optionaler Godot-Szene. Die Bildberechnung ist getrennt. Pro Zeile gab es einen Aufwärmlauf und fünf gemessene Durchgänge unter Windows x64 auf einem Ryzen 9 7950X. Werte sind Mediane der Laufzeit und des vom Betriebssystem gemeldeten höchsten Arbeitssatzes. MB sind dezimal.

| Bäume | `world.glb` in MB | Transformationsdaten in Bytes | Prozess in ms | Spitzenwert in MB |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 0,087 | 20 | 66,7 | 8,61 |
| 256 | 0,157 | 5.120 | 75,1 | 8,77 |
| 4.096 | 1,127 | 81.920 | 110,4 | 19,60 |
| 16.384 | 4,148 | 327.680 | 159,7 | 48,11 |
| 50.000 | 12,438 | 1.000.000 | 333,8 | 129,43 |

Die letzte Zeile steht für 65.600.000 Dreiecke in voller Auflösung. Im Modellpuffer der vollständigen GLB liegen nur 1.312. Eine Kopie aller Positions-, Attribut- und Indexdaten pro Baum würde rechnerisch 3.907.200.000 Bytes benötigen. Das ist eine Hochrechnung der Rohdaten. Die vollständige GLB enthält auch die Hierarchie und eine einzelne Platzierung pro Baum. Deshalb haben ihre Knoten höhere Kosten als die 20 Bytes in `placements.bin`.

Die Kamera im [Auftrag](../examples/world/scale.json) wählte 75 von 1.035 Gruppen und damit 3.621 Bäume mit 1.930.464 Dreiecken. Godot 4.8 bestätigte diese Werte in einem importierten Projekt mit unserem lokalen Test-Build. Der Test prüft Auswahl, Material, Stufen und Ressourcen. Er liefert keine Aussage zu FPS, VRAM oder GPU-Durchsatz.

## Dorf und kleiner Wald

![Vorschau der fertigen Szene aus der internen CPU-Berechnung](atelier/hamlet.png)

Das [Dorf](../examples/world/hamlet.json) enthält 779 Platzierungen von 32 Prototypen. Die Fläche besteht aus 16 Kacheln. Theo baute die gesamte Ausgabe inklusive Godot-Dateien in 645,3 ms bei 25,99 MB Spitzenwert. Das Vorschaubild verwendet eine eigene Berechnung mit 48 Abtastungen und zwei sekundären Streuungen pro Pixel.

| Kennzahl | Alle Objekte | Ausgewählte Gruppen |
| --- | ---: | ---: |
| Objekte | 779 | 667 |
| Statische Gruppen | 273 | 222 |
| Angeforderte Dreiecke | 890.400 | 557.160 |
| Gespeicherte Dreiecke | 45.472 | 49.648 |
| Unterschiedliche Netze | 32 | 40 |
| GLB in Bytes | 3.220.244 | 3.706.992 |

Mit 37,4 % weniger aktiven Dreiecken stieg die Dateigröße um 486.748 Bytes. Benachbarte Gruppen brauchen zum Teil unterschiedliche Detailstufen desselben Prototyps. Im gewählten Ausschnitt befinden sich 94 Objekte in Stufe 0, 424 in Stufe 1 und 149 in Stufe 2. Der Vergleich der beiden Albedobilder bei 640 × 360 und vier Abtastungen ergab 4,16 von 255 als mittlere absolute Abweichung und 22,13 von 255 als quadratischen Mittelwert der Kanalfehler mit anschließender Wurzel. Er erfasst auch ganz ausgeblendete Bereiche des Waldes. Ein größerer Wert für `far` erhöht die Sichtweite.

Blender 5.3.0 las beide Dateien mit korrekten Objekt- und Dreieckszahlen ein. Die Positionen entsprachen allen in der Binärdatei gespeicherten Werten. Die größte Abweichung der Skala lag unter 0,000001. Die separate Godot-Probe prüfte 43 Stufen, 40 Kollisionsformen und den Wechsel beim Bewegen der Kamera einschließlich einer gedrehten Wurzel. Beim kleineren [Wald](../examples/world/forest.json) wechselte die Auswahl von 271 auf 261 Objekte.

Die Simulation eines LRU-Caches für 16 Vertex-Ausgaben ergab über alle 43 Dorfnetze 130.714 verfehlte Zugriffe vor der Umsortierung und 129.961 danach. Bei der Kiefer blieb die Eingabereihenfolge unverändert. Jeder Materialbereich wird separat gemessen. Die Simulation ist kein Hardwareprofil.

## Wiederholung

```sh
python tools/measure/check_world.py target/release/theo -o out/world-check --node node --blender blender --godot godot --sample tools/measure/target/release/theo-sample
```

Die Programme für externe Tests und der Prozessmesser sind optional. Die [neun Dateien](../benchmarks/v09-pc/validator.json) wurden von Khronos ohne Fehler oder Warnung angenommen. Die drei Ordner stimmten bei einem und 16 Modellierungs-Threads vollständig überein. Tests vergleichen die zweistufige Strahlverfolgung mit einzeln transformierten Körpern und 750 direkten Strahlen. Dazu kommen [264 bestandene Rust-Tests im Release-Profil, die bisherigen CLI-Vergleiche mit 0.5.0 und die Agentenkontrollen](../benchmarks/v09-pc/checks.json) sowie [Laufzeiten früherer Befehle](../benchmarks/v09-pc/speed.json).

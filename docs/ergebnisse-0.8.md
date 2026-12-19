# Theo 0.8 · Prozedurale Bauteile

[Rezepte und Maße](generate.md) zeigen die vollständigen Aufrufe. Die generierten Teile verwenden dieselben v1-Dokumente und denselben Prüfer wie handgeschriebene Modelle. Die Vorschau der drei Beispiele wurde im lokalen Renderer berechnet.

## Sichtbare Änderungen und stabile Maße

[448 Eingaben](../benchmarks/v08-pc/generators.json) mit festem Seed-Schema und Grenzwerten bestanden. Dieselbe Eingabe lieferte in den Wiederholungsprüfungen identische Dokumente. Bei Kiefer, Eiche, Wiese, Stein und Gelände erzeugten die Varianten jeweils 32 verschiedene Quelldokumente. Tragende Formen wie Tor, Fenster und Ecke sind an Anschlussmaße gebunden. Dort können verschiedene Seeds dieselbe Geometrie und unterschiedliche Oberflächen ergeben. Die Zahl der Eingaben ist daher keine Anzahl eindeutiger Modelle.

| Rezept | Teile | Gewählte Dreieckszahlen | Größter Silhouettenfehler bei 192 Pixeln |
| --- | ---: | --- | ---: |
| Kiefer | 12 | 1.312, 800, 480 | 1,57 % |
| Schneekiefer | 16 | 1.840, 1.200, 680 | 1,54 % |
| Eiche | 43 | 2.388, 1.600, 1.000 | 2,92 % |
| Herbstbaum | 47 | 2.604, 1.800, 1.100 | 4,21 % |
| Gras mit Blüten | 41 | 924, 840 | 1,30 % |
| Stein mit Moos | 6 | 480, 300, 220 | 1,22 % |
| Gelände | 1 | 1.440, 1.000, 600 | 0,18 % |

Die Budgets wurden pro Modell gewählt. Beim Gras war eine frühere Stufe mit 680 Dreiecken zu grob. Ein Haus mit 160 Teilen besteht fast vollständig aus unveränderlichen Quadern und hat 1.916 Dreiecke. Das angefragte Testlimit von 1.800 blieb unerreichbar. Die Hausprobe verwendet deshalb nur die vollständige Stufe. Die vereinbarte Erhaltung aller Bauteile hat Vorrang.

## Gelände und Öffnungen

Beim ersten Versuch erlaubte ein rein räumlicher Normalentest einzelne Überfaltungen in der Grundrissebene. Der Grenzschutz erhält deshalb auch die Orientierung der XY-Projektion. Der [Kachelvergleich](../benchmarks/v08-pc/tiles.json) las aus 64 Kacheln alle 192 Detaildateien erneut ein. Die 112 gemeinsamen Ränder mit je 50 unterschiedlichen Positionen einschließlich Unterbau stimmten in allen Stufen überein.

Die [Prüfung mit Godot](../benchmarks/v08-pc/generators.json) setzte 36 Strahlen auf das Höhenfeld. Der größte Abstand zum interpolierten Sollwert betrug 0,068 mm. Ein weiterer Test prüfte das Tor. Die anfängliche Gruppierung hatte beide Laternen zu einer durchgehenden Box verbunden. Die korrigierte Fassung hielt neun Strahlen in der Öffnung frei. Die sieben Kontrollen an Pfeilern und Sturz trafen eine Kollision. Zusätzliche Importe prüften Kiefer und Haus. Das Haus bleibt ein geschlossenes Kulissenmodell.

[Khronos](../benchmarks/v08-pc/validator.json) akzeptierte 40 GLBs ohne Warnungen oder Fehler. Dazu kommen 253 Rust-Tests im Release-Profil, die [Vergleiche mit 0.5.0 und Agentenfälle](../benchmarks/v08-pc/checks.json) sowie [Laufzeitproben](../benchmarks/v08-pc/speed.json) der bisherigen Befehle.

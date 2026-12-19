# Theo 0.7 · Oberflächen im Spieleexport

Der [Spieleexport](game.md) kann [Texturen verkleinern oder ein gemeinsames UV-Layout backen](surfaces.md). Die vier Varianten derselben 106 Teile in der Tabelle enthalten identische Geometrie pro Stufe. Die vier Kachelbilder werden im kleineren Export bis auf 128 Pixel pro Seite reduziert. Ein Atlas ist eine einzelne gemeinsame Textur mit bearbeitbaren UV-Inseln und Tangenten.

| Variante | Volles GLB | GLB mit 2.000 Dreiecken | Bilder pro GLB | Farbfehler am vollen Modell |
| --- | ---: | ---: | ---: | ---: |
| Eingabematerial | 896.092 B | 743.784 B | 4 | Referenz |
| Kacheln bis 128 | 414.820 B | 262.508 B | 4 | 0,79 % |
| Atlas 512 | 725.436 B | 473.824 B | 1 | 4,27 % |
| Atlas 1024 | 1.335.952 B | 1.074.988 B | 1 | 3,47 % |

Für diesen Wagen ist die Kachelvariante mit 128 Pixeln die beste Wahl für einen kleinen Download. Der Atlas mit 1.024 Pixeln eignet sich eher als Grundlage für eine nachträgliche Bemalung. Beim 512er-Atlas belegen 2.511 gespeicherte Dreiecke jeweils weniger als ein Quadratpixel. Der 1024er hat bei voller Geometrie keine solchen Dreiecke, in Stufe 1 noch sechs. Die kleinste Fläche lässt sich mit `--min-uv-area` prüfen.

**Messverfahren.** Blender 5.3.0 lädt jedes GLB neu, prüft Teilzuordnung, Scheitelpunkte, Metallanteile und Rauheit und tastet die eingelesenen Materialien an allen Dreiecksschwerpunkten ab. Angegeben ist die flächengewichtete Wurzel des mittleren quadratischen Fehlers der sRGB-Kanäle relativ zu 255. Lokale Spitzen können darüber liegen. Das Theo-Protokoll verwendet eigene Stichproben. Beide Ergebnisse sind [für Blender](../benchmarks/v07-pc/blender.json) und [für Theo](../benchmarks/v07-pc/surfaces.json) verfügbar.

Ein [unabhängiger Leser](../benchmarks/v07-pc/attributes.json) kontrollierte 22 GLBs von zehn Objekten und Varianten einschließlich glatter Flächen, Spiegelung, Hohlraum, Wiederholungen und mehrerer Materialien. Für die Atlasstufen waren die UVs überlappungsfrei, alle Dreiecke hatten positive Fläche im Betrag und die ausgelesenen Tangenten waren orthogonal zu den Normalen. [Khronos](../benchmarks/v07-pc/validator.json) meldete bei 32 GLBs samt Kollisionsdateien keine Warnungen oder Fehler. Die [Godot-Probe](../benchmarks/v07-pc/godot.json) bestand mit allen drei Stufen des Wagens und vier Boxen.

Der Release-Lauf umfasste 247 Rust-Tests. Die [Vergleichsprüfungen](../benchmarks/v07-pc/checks.json) gegen 0.5.0 umfassen 684 Programme und 32 Bild- und Materialvergleiche. Alle 96 bekannten Agentenfälle blieben im vereinbarten Rahmen. [Zeitstichproben](../benchmarks/v07-pc/speed.json) betreffen die unveränderten Modellbefehle und sind vom Atlasexport getrennt.

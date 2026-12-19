# Theo3D 1.0.0 · Lokale Abnahme

**Geprüft am 19. Dezember 2026 unter Windows x64** auf einem Ryzen 9 7950X mit 32 logischen Prozessoren. Rust 1.100.1 und 1.85.0, Blender 5.3.0, Godot 4.8 als eigener lokaler Build. Die Versionsnummer bezieht sich auf den [Vertrag der Kommandozeile](cli.md). Sie ist keine Aussage über den gesamten Funktionsumfang von Blender. Die Plattformen Linux und macOS sind für diese Fassung im Workflow vorgesehen. Für beide liegen hier keine ausgeführten Testergebnisse vor.

## Was 1.0 umfasst

[0.6](ergebnisse-0.6.md) führt die Vereinfachung und den Export mit Kollisionsformen ein. [0.7](ergebnisse-0.7.md) ergänzt UV-Inseln, Tangenten und Größenkontrolle bei Texturen. [0.8](ergebnisse-0.8.md) erzeugt editierbare Pflanzen, Steine, Landschaften und Gebäudemodule aus Rezepten. [0.9](ergebnisse-0.9.md) setzt Modelle in größeren Szenen mehrfach ein. Mit 1.0 kommen ein lokaler Selbsttest, die dokumentierte Prozessschnittstelle, engere Prüfungen für Aufträge und sechs Eingabeschemas hinzu. [Prüfplan](plan-0.6-1.0.md) · [Änderungen](../CHANGELOG.md)

## Wiederholbarkeit

| Prüfung | Beobachtung |
| --- | --- |
| [Build und Formate](../benchmarks/v10-pc/release.json) | 268 Tests je Lauf, jeweils Debug und Release mit beiden Rust-Versionen. 13 Tests je Profil für das Messwerkzeug auf dem aktuellen Compiler. Formatierung, Clippy und API-Dokumentation bestanden. |
| [Funktionsprüfung](../benchmarks/v10-pc/info.json) | `theo info --check` prüfte Bohrung, PNG, GLB, Generator, zwei Instanzen und eine Modellkorrektur ohne Arbeitsdateien. |
| [Anleitungen](../tools/measure/check_examples.py) | 32 Befehle und zwei eingebettete JSON-Aufträge ausgeführt. Die Schemaprüfung akzeptierte 59 Beispiele einschließlich generierter Modelle und Materialdateien und erkannte 22 absichtlich fehlerhafte Fälle. |
| [Vergleich mit 0.5.0](../benchmarks/v10-pc/checks.json) | 684 Eingaben, davon 644 direkte Exporte und 40 erwartete Ablehnungen. Keine Abweichung der gemessenen Antworten, Pläne und Ausgaben nach Angleichung der eingebetteten Versionsangabe. Weitere 32 Vergleiche umfassen vier Modelle mit GLB, glTF und sechs Bildkanälen. |
| [Sitzungen](../benchmarks/v03-pc) | Die drei aufgezeichneten Befehlsfolgen für Grundfälle, Varianten und Handwagen stimmen mit den bisherigen Ergebnissen überein. |
| [Agent und MCP](../benchmarks/v10-pc/checks.json) | 60 von 60 Zielkorrekturen, davon 42 im ersten Vorschlag. 12 unveränderte Kontrollen und 24 erwartete Stopps. 27 MCP-Anfragen. Die 96 Agentenfälle waren bekannt. Diese Wiederholung prüft bestehendes Verhalten. |
| [Khronos](../benchmarks/v10-pc/release.json) | 288 Dateiprüfungen einschließlich Varianten und Wiederholungen, ohne Fehler oder Warnungen. Alle 630 [informativen Hinweise](../benchmarks/v10-pc/surface-validator.json) betrafen Tangenten ohne zugewiesene Normal Map. Der Atlas liefert die Tangenten für weitere Bearbeitung mit. |
| [Grenzfälle](../benchmarks/v10-pc/million.json) | Zwei GLBs mit je 1.000.000 Dreiecken, mit und ohne Material. Eine anschließende zu große Eingabe ließ die vorhandenen Dateien intakt. Auch [Bildgrenzen](../benchmarks/v10-pc/limits.json) wurden geprüft. |

## Direkter Vergleich mit Blender

Der [Vergleich](../benchmarks/v10-pc/decimate.json) nimmt in beiden Fällen dieselbe Ausgangsgeometrie und dieselben ganzzahligen Teilbudgets. Blender verwendet Decimate. Die unabhängige Kontrolle importiert die Ergebnisse und prüft je vier Richtungen auf einem 512er Raster. Der Silhouettenfehler ist der Anteil geänderter Pixel an der Vereinigungsfläche. Die Volumenspalte nennt den größten Betrag der relativen Änderung eines einzelnen Teils.

| Modell und Ziel | Silhouette Theo | Silhouette Blender | Volumen Theo | Volumen Blender |
| --- | ---: | ---: | ---: | ---: |
| Handwagen 5.000 | 0,019 % | 0,017 % | 0,57 % | 4,53 % |
| Handwagen 2.000 | 1,34 % | 1,42 % | 5,23 % | 35,13 % |
| Kugel 240 | 1,39 % | 1,20 % | 0,07 % | 1,60 % |
| Rohr 160 | 6,90 % | 9,17 % | unter 0,01 % | 2,98 % |

Beide Werkzeuge trafen alle vier Zielzahlen. Bei 2.000 Dreiecken blieben die 106 Teile des Handwagens erhalten. Die größte Verschiebung einer Teilbegrenzung betrug bei Theo 0 mm und bei Blender 10,63 mm. Bei der Kugel und der feineren Wagenstufe war die Silhouette von Blender näher am Original. Die vier Ansichten erfassen weder jede verdeckte Fläche noch die Funktion einer Baugruppe.

Für beide Wagenstufen zusammen benötigte Theo im Median 23,47 ms für Referenzbilder und Planung und 4,59 ms für die Reduktion. Der vollständige Aufruf einschließlich Prozess und Dateien benötigte 108,24 ms. Im bereits laufenden Blender dauerte der reine Modifikatorschritt pro Stufe 5,78 und 6,05 ms. Import, Planung, Export und Bildkontrolle sind darin nicht enthalten. Ein erster Durchlauf und fünf weitere pro Modell. Der [separate Prozessstart](../benchmarks/v10-pc/startup.json) lag bei 11,78 ms für die Versionsabfrage und 1.351,90 ms für einen leeren Blender-Hintergrundprozess. Ein allgemeiner Geschwindigkeitsfaktor wäre aus diesen unterschiedlichen Tätigkeiten nicht ableitbar.

Für [16 ältere Aufrufe](../benchmarks/v10-pc/speed.json) mit drei Aufwärmläufen und je 21 Messungen in zwei laufenden Prozessen beträgt der Median der Zeitverhältnisse 0.5.0 geteilt durch 1.0.0 rund 1,002. Die bisherigen Befehle liegen in diesem Lauf praktisch gleichauf. Die Werte einzelner Aufgaben streuen.

## Oberflächen und Bilder

Der [Reimport der Texturen](../benchmarks/v10-pc/surface-import.json) bestätigt am vollständigen Wagen nach der Verkleinerung auf 128 Pixel rund 0,79 % flächengewichteten sRGB-Fehler an den Dreiecksmittelpunkten. Die Datei sinkt von 896.092 auf 414.820 Bytes. Die [Attributprüfung](../benchmarks/v10-pc/surface-checks.json) liest die GLBs erneut und prüft UVs und Tangenten. Die gewählten Stützstellen sind keine Garantie für jede Ansicht, Naht oder Vergrößerung.

Die [Blender-Vergleichsfälle](../benchmarks/v10-pc/comparisons.json) umfassen 16 Grundaufgaben, acht Varianten, den Handwagen und 24 Oberflächenfälle. Hinzu kommen zwei Gruppen mit acht und sechs Rückimporten. Bei vier [Kameraproben](../benchmarks/v10-pc/import.json) gab es keine Abweichung der Silhouette oder Teilekennung. Auch die [korrigierte Lokomotive](../benchmarks/v10-pc/import-agent.json) wurde eingelesen. In sechs [unbeleuchteten Farbvergleichen](../benchmarks/v10-pc/color.json) stimmten 239.744 RGBA-Pixel überein. Diese Vergleiche messen keine Gleichheit von Lichtsimulationen. [Bilder und Rauschfilter](../benchmarks/v10-pc/images.json)

## Szenen und Skalierung

* [448 Rezeptläufe](../benchmarks/v10-pc/generators.json), 14 Beispiele und vier Importe in Godot. Die 36 Bodenstrahlen trafen mit einer größten Abweichung von 0,068 mm. Am Tor blieben neun Strahlen frei, sieben trafen. Die [112 gemeinsamen Kanten](../benchmarks/v10-pc/tiles.json) von 64 Kacheln stimmten bei 1.440, 1.000 und 600 Dreiecken exakt überein.
* Das [Dorf](../examples/world/hamlet.json) speichert für 779 Platzierungen 45.472 Dreiecke und stellt damit 890.400 dar. Die Abstandsauswahl enthält 667 Platzierungen und 557.160 Dreiecke. Die sichtbare Datei ist mit 3.706.992 statt 3.220.244 Bytes größer, weil sie mehrere Stufen desselben Modells enthält. Blender bestätigte beide Anordnungen. Godot prüfte 43 Stufen und 40 Kollisionsformen.
* Im [Skalierungstest](../benchmarks/v10-pc/worlds.json) mit 50.000 Kiefern ergibt die vollständige Anordnung 65,6 Millionen Dreiecke. Die Geometrie liegt gemeinsam vor. `world.glb` belegt 12,44 MB. Nach einem Aufwärmlauf betrugen die Mediane von fünf vollständigen Exporten 281,16 ms und 129,51 MB maximaler Prozessarbeitssatz. Beim Dorf lagen diese Werte bei 643,55 ms und 25,89 MB. Gemessen wurden der lokale Export einschließlich der Godot-Dateien und der Start des Prozesses, ohne Vorschaurendering und ohne Import. Daraus folgt keine Bildrate. Bei einem und 16 Modellierungs-Threads stimmten die Exportdateien aller drei Szenen überein.

## Aufwand für Programme

Unter `o200k_base` brauchen die 24 [Sprachaufgaben](../benchmarks/v10-pc/language.json) 534 Tokens in der Kurzform und 2.136 für vollständige Blender-Python-Skripte. Das ergibt 75 % Ersparnis. Gegen kürzere Blender-Fragmente mit zusammen 1.776 Tokens sind es 69,93 %. Die allgemeinen Ziele von 90 % beim Skript und 70–90 % beim gesamten Austausch bleiben offen. Der [Kontexttest](../benchmarks/v10-pc/context-check.json) zählt Hilfetext getrennt. Bei den 96 Agentenkontrollen summierten sich kompakte Aufträge und Antworten auf 19.439 Tokens, mit vollständiger Änderungsfolge auf 35.499. Es wurden weder Sprachmodellaufrufe noch Bildübertragungen gemessen.

Die [Entwickleranleitung](../CONTRIBUTING.md) nennt die reproduzierbaren Grundprüfungen. Statische Modelle, überprüfbare Exporte und lokale Korrekturen bilden den Umfang der 1.0. Die Messungen treffen keine Aussage über Animation, Rigging, Sculpting, Simulation oder interaktive Bedienung.

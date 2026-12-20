# Theo3D 1.2.0 im Praxistest

Die [Gezeitenlaterne im Abendlicht](atelier/tide-lantern-dusk.png) brauchte auf diesem Rechner mit der Grafikkarte **0,491 Sekunden**, mit der CPU **4,081 Sekunden**. Beim winzigen Würfel war die CPU deutlich schneller. Wer viele einzelne Vorschaubilder erzeugt, sollte die Größe der eigenen Aufträge mitmessen.

[GPU einrichten](gpu.md) · [Modell](../examples/tide-lantern.json) · [Beleuchtung](../examples/looks/tide-lantern-dusk.json) · [Testbefehle](../CONTRIBUTING.md)

## Bilder mit Theos eigenem Renderer

Windows x64, Ryzen 9 7950X, bis zu 28 CPU-Threads und eine GeForce RTX 4080 SUPER. Jeder Auftrag startete einen neuen Prozess. Gemessen wurde die Zeit bis zum Prozessende einschließlich Einlesen, Aufbau, Geräteinitialisierung, Rendern, PNG und gegebenenfalls GLB. Pro Gerät und Motiv lief zuerst ein Aufwärmdurchgang. Die Reihenfolge wechselte, der Median stammt aus den folgenden fünf Läufen.

| Motiv | Auflösung | Samples pro Pixel | CPU | Vulkan | Schnellere Variante |
| --- | ---: | ---: | ---: | ---: | --- |
| Würfel | 96 × 96 | 4 | 17,1 ms | 367,5 ms | CPU um Faktor 21,48 |
| Laterne | 528 × 640 | 16 | 4,081 s | 0,491 s | GPU um Faktor 8,32 |
| Dorf | 1152 × 648 | 16 | 10,749 s | 1,223 s | GPU um Faktor 8,79 |

Die fünf Ausgaben je Gerät und Motiv waren untereinander bytegleich. Vergleicht man beide Geräte, lag die mittlere absolute Abweichung der RGB-Kanäle bei 0,000 für den Würfel, 0,062 für die Laterne und 0,022 für das Dorf auf einer Skala von 0 bis 255. Einzelne Kanäle wichen bei Laterne und Dorf um bis zu 106 bzw. 110 Stufen ab. Die GPU rechnet mit einfacher Genauigkeit, der CPU-Pfad mit doppelter. Insbesondere Kanten, Glas und reflektierte Strahlen können unterschiedlich ausfallen.

Das Dorf enthält 890.400 platzierte Dreiecke. Die GPU speichert die 45.472 Dreiecke der Vorlagen und deren Platzierungen getrennt. Das Erstellen der Netze, die Nachbearbeitung und das Schreiben der Dateien bleiben CPU-Arbeit. `--device gpu` verlangt Hardware mit Vulkan Ray Queries. `--device auto` versucht die GPU und meldet einen eventuellen Rückfall auf die CPU. Ohne Geräteangabe gilt `cpu`.

[Einzelzeiten, Streuung und Bildprüfsummen](../benchmarks/v12-pc/render.json) · [Messskript](../tools/measure/check_v12_render.py)

## Modellieren und als GLB speichern

Die 25 Aufgaben reichen von Würfeln und Rohren über eine Bank und ein Rad bis zum Wagen mit 106 Teilen. Die Eingaben sind fest vorgegebene, ausführbare Programme. Theo 1.2.0 und Blender 5.3.0 waren bereits geöffnet. Jeder Auftrag durchlief die Standardeingabe bis zur fertigen GLB und der Bestätigung. Programmstart, Leeren der Szene, Verschieben der Ausgaben und die anschließende Prüfung sind ausgenommen. Theo nutzte keinen Graph-Cache. Die Reihenfolge der Programme wechselte, die erste Aufgabe rotierte.

| Zeitmaß | Theo | Blender | Verhältnis Blender zu Theo |
| --- | ---: | ---: | ---: |
| Alle 25 Aufgaben je Runde | 122,44 ms | 401,01 ms | 3,28× |
| Nur der Wagen | 8,38 ms | 212,33 ms | 25,32× |
| Runde ohne den Wagen | 114,06 ms | 188,55 ms | 1,65× |

Nach einer Aufwärmrunde wurden neun Runden gemessen. Die Werte sind jeweils eigene Mediane. Für die letzte Zeile wurde der Wagen vor der Medianbildung aus jeder Runde entfernt. Er beeinflusst das Gesamtergebnis besonders stark. Der Median der 25 einzelnen Zeitverhältnisse liegt bei **1,54×**. In dieser Auswahl hatte Theo bei allen 25 Aufgaben den geringeren Median. Die Ergebnisse lassen sich nur auf vergleichbare Aufgaben und Skripte übertragen.

Das Messwerkzeug las in jeder Runde beide GLBs erneut ein und verglich die Teile unter anderem anhand der Abmessungen, Flächen, Volumina und Oberflächenstichproben. Alle 250 Paare einschließlich der Aufwärmrunde bestanden die Prüfung. Unterschiedliche Triangulierung bleibt möglich. Beim Wagen wurden beispielsweise 7.524 Dreiecke für Theo und 7.436 für Blender gezählt.

[Einzelwerte und Runden](../benchmarks/v12-pc/warm.json) · [Zeitmessung](../tools/measure/check_v12_warm.py) · [Geometrievergleich](../benchmarks/v12-pc/tokens.json)

## Textlänge der 25 Modellierungsaufgaben

Die Tabelle zeigt über alle Aufgaben summierte Texttokens mit `o200k_base` aus `tiktoken-rs 0.12.1`. Nachrichten wurden einzeln gezählt. Jede Zeile beschreibt eine eigenständige Variante.

| Umfang | Theo | Blender | Weniger Tokens mit Theo |
| --- | ---: | ---: | ---: |
| Modellierprogramm allein | 498 | 1.663 | 70,05 % |
| Gleiche Aufgabe, JSON mit Quelltext und gleiche Erfolgsantwort | 1.522 | 2.765 | 44,95 % |
| Gleiche Aufgabe, aufgerufene Befehlsargumente als JSON und gleiche Erfolgsantwort | 1.797 | 4.742 | 62,10 % |

Die erste Zeile lässt Blenders Vorbereitung und Export weg. Die zweite setzt für beide Werkzeuge eine installierte Schnittstelle voraus. Die dritte enthält auch die jeweiligen Start- und Exportbefehle. In allen drei Varianten war der Theo-Text für jede der 25 Aufgaben kürzer. Die [Rohdaten](../benchmarks/v12-pc/tokens.json) zählen Konsolenausgaben getrennt, weil deren Weitergabe vom aufrufenden Werkzeug abhängt.

Das [Skript](../tools/measure/check_v12_tokens.py) prüft lokale Dateien und ruft kein Sprachmodell auf. Daher sagen die Zahlen nichts über abgerechnete Chat-Tokens aus. Anleitungen, Systemtext, interne Verarbeitung, Bilder, Fehlversuche, Nachrichtenrahmen und Caching sind ausgenommen. Bei einem vorhandenen Modell, das per Dateiname geladen wird, kann der Unterschied sehr klein ausfallen.

## Funktionsprüfung und Kompatibilität

* Rust 1.100.1 und 1.85.0 bestanden pro Compiler und Profil 306 Tests. Die lokalen Debug-Profile nutzten Optimierungsstufe 1 ohne Debugsymbole. Die zwei separat markierten Hardwaretests bestanden auf der RTX 4080 SUPER und der integrierten AMD Radeon Graphics. Der reine CPU-Build bestand auf dem aktuellen Compiler je 305 Tests. Beim separaten Messwerkzeug waren es je 13.
* Auf beiden GPUs wurden die sechs Bildausgaben sowie die Gerätewahl bei `game`, `world` und `generate` geprüft. Die exportierten Modelle blieben beim Wechsel zwischen `cpu`, `gpu` und `auto` bytegleich. Formatierung, Clippy und Rustdoc liefen erfolgreich.
* Der [Vergleich mit 1.1.0](../benchmarks/v12-pc/migration.json) umfasste 684 Eingaben mit 644 erfolgreichen Exporten und 40 erwarteten Ablehnungen sowie 32 Ausgaben mit Materialvorgaben. Es gab keine unerwarteten Abweichungen.
* Die Zusatzprüfungen deckten 40 Befehle und Aufträge aus der Dokumentation, 63 gültige und 35 ungültige Schemafälle, 448 Generatoraufträge sowie 96 Agentenfälle ab.
* Der Khronos-Validator `2.0.0-dev.3.10` meldete bei 296 Prüfungen einschließlich Wiederholungen null Fehler und null Warnungen. Alle 630 Hinweise betrafen ungenutzte Tangenten der Oberflächentests.
* Blender 5.3.0 und ein lokaler Godot-4.8-Build importierten die Abendvariante der Laterne mit 153 Netzen, 63.988 Dreiecken, acht Materialien, sechs Lichtern und einer Kamera. Vier Materialien tragen Klarlack. Für Flächenlicht, Tiefenschärfe, Patina, atmosphärische Effekte und Filmkurve bleibt die Lichtdatei erforderlich.

[Prüfergebnisse](../benchmarks/v12-pc/release.json) · [Messwerte für 1.1](ergebnisse-1.1.md)

Diese Prüfung lief lokal auf Windows x64. Linux, macOS, weitere Treiberversionen und andere GPUs sind hier ungeprüft. Die Hardwaretests umfassen kleine Referenzszenen. Sie garantieren keine identischen Bilder auf jeder Grafikkarte.

# Theo3D 1.3.0 im Praxistest

Die Messungen unten dokumentieren die ursprüngliche Fassung. Für 1.3.5 siehe die [Patch Notes](patchnotes-1.3.5.md), die [Messungen mit TheoScript](results.md#135) und die [Rohdaten](../benchmarks/v135-pc/theoscript.json).

Bei der [Wassermühle](../examples/world/brook.json) reduzierte `"sampling":"stratified"` bei zwölf Proben pro Pixel die Schwankung zwischen sechs Zufallsstarts um **26,6 %**. Bei 32 Proben sank sie um **17,9 %**. In beiden Fällen wurden gleich viele Primärstrahlen und gleich viele indirekte Lichtwege pro Treffer angefordert wie mit der bisherigen Halton-Folge.

![Die Wassermühle mit Strömung, Wurzeln und Lichtschacht](atelier/brook.png)

Die 21 Modelle der Mühle enthalten zusammen 63.436 Dreiecke. Mit 1.599 Platzierungen ergeben sich 912.580 Dreiecke. Das Bild entstand mit Vulkan auf der GeForce RTX 4080 SUPER bei 1.600 × 900 und 96 Proben pro Pixel. Für den Einstieg genügen die 640 × 360 und acht Proben aus dem [mitgelieferten Licht](../examples/world/brook-light.json).

```sh
theo world examples/world/brook.json --preview --device auto --look examples/world/brook-light.json -o mill --stats
```

Öffne `mill/world.png`. Für ein zweites Bild ändere `time` in einer Kopie der Lichtdatei von 0,25 auf 1,5 Sekunden und wähle einen neuen Ausgabeordner. Die Wellen, Schaumkämme und Nebelschleier ändern sich. Alle drei GLBs bleiben bytegleich. Die Wassertropfen im Mühlenbeispiel sind statische Geometrie. Einzelheiten stehen in der [Anleitung zu Wasser und Licht](water.md).

## Schwankung und Fehler zum Referenzbild

Der [Versuch](../tools/measure/check_v13_noise.py) verwendet 384 × 216 Pixel, drei Streuereignisse, zwei indirekte Pfade, dieselbe Kamera und sechs feste Seeds je Einstellung. Der Rauschfilter blieb aus. Die Messwerte beziehen sich auf die fertigen sRGB-Kanäle von 0 bis 255. Der Fehler zum Referenzbild ist die Wurzel aus dem Mittel der quadrierten Abweichungen (RMSE).

| Proben je Pixel | Folge | Schwankung zwischen Seeds | Fehler zum Referenzbild |
| ---: | --- | ---: | ---: |
| 12 | Halton | 10,381 | 10,822 |
| 12 | Geschichtet | 7,615 | 8,145 |
| 32 | Halton | 5,915 | 6,202 |
| 32 | Geschichtet | 4,854 | 5,187 |

Für die Schwankung wurde je Pixel und Kanal die Stichprobenvarianz über die sechs Bilder berechnet, über alle Kanäle gemittelt und die Wurzel gezogen. Als Referenz diente der Mittelwert zweier Bilder mit je 256 Proben und unabhängigen Seeds, eines pro Verfahren. Schon diese beiden Einzelbilder weichen um 2,683 Stufen im quadratischen Mittel voneinander ab. Das Ergebnis gilt für diese Szene und die festgehaltenen Einstellungen. [Rohdaten der 26 Bilder](../benchmarks/v13-pc/noise.json)

## CPU und Vulkan

Der [Gerätetest](../tools/measure/check_v13_render.py) vergleicht dieselbe Einstellung bei 960 × 540 Pixeln und 16 Proben. Jeder Wert beschreibt die Abweichung zur CPU auf einem Ryzen 9 7950X.

| Vulkan-Gerät | Mittlerer absoluter Fehler | RMSE | Größte Abweichung |
| --- | ---: | ---: | ---: |
| GeForce RTX 4080 SUPER | 0,221 | 0,660 | 42 |
| AMD Radeon Graphics | 0,232 | 0,680 | 37 |

Bei der RTX stimmten 357.273 von 518.400 Pixeln in allen drei Kanälen überein. Bei 99 % der Pixel wich kein Kanal um mehr als drei Stufen ab. Zwei Pixel überschritten 40. Unterschiede bei dünnen Konturen und Reflexen bleiben trotz kleiner Mittelwerte sichtbar. Derselbe CPU-Build erzeugte bei einem und mehreren Threads identische kleine Bilder. Eine separate Fassung ohne GPU-Unterstützung bestand denselben Zeit- und Wiederholungstest. [Bildmessung](../benchmarks/v13-pc/watermill.json)

## Was im Modell ankommt

Blender 5.3.0 und ein lokaler Godot-4.8-Build importierten aus `world.glb` jeweils 1.599 Mesh-Instanzen und 912.580 Dreiecke. In Blender hatten alle 14 dafür vorgesehenen Materialeinträge einen Faserglanz. Die Struktur von Rinde und Moos, die Wasserbewegung und der gerichtete Nebel gehören zum Theo-Renderer. Bewahre die Welt und den Look als JSON auf.

## Text für die Modellierung

Bei [25 festen Aufträgen](../benchmarks/v13-pc/tokens.json) benötigte Theo 498 Programm-Tokens und Blender-Python 1.663. Mit einheitlichem Auftrag, Quelltext in einem JSON-Feld und einer gemeinsamen Erfolgsmeldung ergaben sich 1.522 gegenüber 2.765 Tokens. Alle Modellpaare bestanden die Geometrieprüfung. Die Reduktion beträgt beim Programmtext 70,1 %, beim definierten Austausch 45,0 %. Sie entspricht den Werten aus 1.2. Die Zählung mit `o200k_base` schließt Bilddaten, Werkzeugauswahl, Wiederholungen und Unterhaltungen aus. Der vollständige Verbrauch eines Modellaufrufs bleibt offen.

## Prüfstand

* Windows x64, Rust 1.100.1 und 1.85.0. Je Compiler und Profil bestanden 320 Tests. Drei zusätzliche Hardwaretests liefen auf jeder der beiden GPUs.
* Je 319 Tests bestanden in den beiden CPU-Profilen ohne GPU-Funktionen. Das Messwerkzeug bestand jeweils 13 Tests. Formatierung, Clippy und Rustdoc liefen ohne Fehler.
* 41 Aufträge aus den Anleitungen, 96 Agentenfälle und die MCP-Gegenprüfung bestanden. Die Schemata akzeptierten 68 gültige Beispiele und wiesen 45 ungültige zurück.
* Der Khronos-Prüfer meldete bei 305 Prüfungen einschließlich wiederholter Ausgaben keine Fehler oder Warnungen. 630 Hinweise stammen aus den Tests für Oberflächen.
* Der [Abgleich mit 1.2](../benchmarks/v13-pc/migration.json) prüfte 684 Anfragen und 32 gestaltete Exporte nach Vereinheitlichung der Versionsangaben. Es gab keine Abweichung.

[Prüfergebnisse](../benchmarks/v13-pc/release.json) · [Testbefehle](../CONTRIBUTING.md) · [Messwerte für 1.2](ergebnisse-1.2.md)

Linux, macOS und weitere Treiber wurden hier nicht ausgeführt. Die Messung belegt weder einen allgemeinen Geschwindigkeitsvorteil noch eine einheitliche Bildqualität über alle Geräte und Szenen.

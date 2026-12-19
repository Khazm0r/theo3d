# Theo 0.4.0 · Bilder auf dem Ryzen 9 7950X

**19. Dezember 2026 · lokale Windows-Ausgabe für x64**

Theo erzeugt jetzt eigene PNGs direkt aus den geprüften Modellen. Ein und dieselbe Gestaltung kann in eine GLB oder glTF mit Material, Texturen, Kamera und Licht einfließen. Die ausführbare Datei braucht dafür weder Blender noch einen Grafiktreiber. Der [Abnahmeplan](plan-0.4.md) hält die Anforderungen fest. [Anleitung](../skills/theo/references/bilder.md), [Verfahren](render.md), [Prüfbefehle](benchmarks.md) und [Rohdaten](../benchmarks/v04-pc) ergänzen diesen Bericht.

![Die Himmelsuhr aus der nativen Ausgabe von Theo](bilder04/himmelsuhr.png)

```sh
theo -f examples/himmelsuhr.theo --look examples/looks/himmelsuhr.json -o uhr.png
theo -f examples/himmelsuhr.theo --look examples/looks/himmelsuhr.json -o uhr.glb
theo -f examples/himmelsuhr.theo --look examples/looks/himmelsuhr.json --pass depth --samples 1 -o tiefe.png -m image
```

Die [Himmelsuhr](../examples/himmelsuhr.theo) ist ein Tischplanetarium mit lackiertem Zifferblatt, mehreren Metallringen und farbigen Kugeln. Der [Look](../examples/looks/himmelsuhr.json) enthält neun Werkstoffe, davon sechs mit Texturen. Die Standardansicht hat 960 × 900 Pixel, 96 Primärstrahlen pro Pixel und maximal drei weitere Streuereignisse pro Pfad. Für die größere Ausgabe ergänzt `--size 1440x1350 --samples 100` den ersten Befehl.

Der [Blender-Import](../benchmarks/v04-pc/import.json) fand mit 1 µm Toleranz 297 sich berührende oder schneidende Teilepaare. Alle 239 Teile sind über solche Kontakte mit dem Bodenstück verbunden. Die drei seitlichen Arme schneiden den großen äußeren Ring nicht. Manche Schmuckelemente greifen bewusst ineinander. Die Prüfung betrifft ein unbewegtes Schaustück. Sie bescheinigt weder Bewegungsfreiheit noch Fertigbarkeit oder Tragfähigkeit.

## Bilder unabhängig kontrollieren

Die [zehn analytischen Fälle](../benchmarks/v04-pc/images.json) decken 336.512 Pixel ab. Alle stimmen mit der berechneten Abdeckung oder Grundfarbe überein. Dazu gehören die durchbrochene Platte, eine verborgene Innenhülle und die diagonale Teilung der Würfelfläche. Die Mitte einer 128 × 128 großen Würfelmaske ist ein geschlossenes weißes Quadrat von exakt 64 × 64 Pixeln. Bei 1, 4 und 32 Threads liefern alle sechs Kontrollläufe jeweils bytegleiche PNGs.

Die drei kleinen Vergleichsbilder wurden vor der abschließenden numerischen Korrektur an einer sehr schmalen Kante festgehalten. Für Getriebe und Handwagen war der RGB-Fehler null. Bei der Uhr lag der mittlere absolute Fehler bei 0,00001 und die Wurzel des mittleren quadratischen Fehlers bei 0,00497. Der größte Einzelfehler betrug drei Stufen auf der Skala von 0 bis 255. Die Grenzwerte für die beiden Mittelwerte waren 0,1 und 0,75.

Für einen zweiten Prüfweg las Blender 5.3.0 die Dateien neu ein. Das [Skript](../tools/measure/check_v04_import.py) erzeugte Sichtstrahlen aus der importierten Kamera und wertete sie mit Blenders räumlichem Index aus. Für die Grundfarbe wurden die importierten Texturen ausgelesen, die UV-Koordinaten interpoliert und die Texel linear gefiltert.

| Szene | Teile | Dreiecke | Positionen | Attributpunkte | Bildpunkte | Treffer |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Würfel, glTF | 1 | 12 | 8 | 24 | 16.384 | 4.096 |
| Getriebe, GLB | 13 | 8.532 | 4.224 | 8.908 | 24.576 | 9.772 |
| Handwagen, GLB | 106 | 7.524 | 3.956 | 8.036 | 24.576 | 7.269 |
| Himmelsuhr, GLB | 239 | 99.600 | 50.230 | 60.289 | 34.560 | 12.461 |

An 100.096 Bildpunkten gab es **keinen Unterschied bei Silhouette oder Teilkennung**. Unter den 33.598 Treffern lagen 24.640 auf texturierten Flächen. Maximaler Fehler je Grundfarbkanal war eine Stufe. Die maximale Tiefenabweichung betrug 1,9848 von 65.535 Stufen, die der Normalen 0,9471 von 255 Stufen. Die zusätzlichen Attributpunkte erlauben eigene Normalen und UVs an scharfen Kanten und Nähten. Die ursprünglichen Modellkennzahlen bleiben erhalten.

Die Beleuchtung fremder Programme kann anders aussehen. Der Studioboden, die Umgebung, der Winkelradius für weiche Schatten, die Belichtung und der Rauschfilter werden nur für das native Bild benutzt. Die glTF überträgt die unterstützten PBR-Werte, Bildtexturen, Kameraprojektion und punktförmige bzw. gerichtete Lichtquellen.

## Strahlsuche, Licht und Bildrauschen

Beim [Vergleich der Strahlsuche](../benchmarks/v04-pc/render-profile.json) lieferten 16.384 Strahlen auf 2.220 Flächen dieselben 6.038 Treffer in der direkten und der beschleunigten Variante. In diesem isolierten Durchlauf dauerte die direkte Suche 731 ms und die beschleunigte 3,76 ms zuzüglich 0,18 ms Aufbau. Das Verhältnis gilt nur für diese Abfrage. Eine zweite Reihe mit 131.072 gemischten Strahlen ergab 43.158 Treffer. Flächennummern, Entfernungen, Interpolationsgewichte und Sichtbarkeit stimmten einschließlich der Schattenendpunkte überein.

Die numerische Integration der weißen Reflexionsfunktion verwendete 768 Winkelschritte und 1.536 Azimutschritte auf der symmetrischen Hälfte des Halbraums. Vier Blickwinkel, vier Rauheiten und fünf Metallanteile lieferten Werte von 0,30685 bis 0,99571 bei einer Obergrenze von 1,005 einschließlich Quadraturtoleranz. Die drei Zwischenwerte des Metallanteils folgen aus der linearen Mischung der beiden Endpunkte. Das Gitter prüft ausgewählte Materialien und Winkel. Es ist kein allgemeiner Beweis für Energieerhaltung oder ein Qualitätsurteil über die schnelle Studiovorschau.

Beim Getriebe wurden 16 Stichproben pro Pixel mit einer zweiten Aufnahme aus 512 Stichproben und anderem Seed verglichen. Bei 420 × 280 Pixeln sank der mittlere absolute Farbfehler durch den [Rauschfilter](../benchmarks/v04-pc/images.json) von 4,258 auf 1,724, also um **59,5 %**. Der quadratische Fehler mit Wurzel sank von 7,073 auf 4,342. Einzelne feine Reflexe blieben deutlich unterschiedlich. Die Referenz ist selbst ein stochastisch berechnetes Bild.


## Zeit und Speicher

Die [Windows-Messung](../benchmarks/v04-pc/speed.json) umfasst Prozessstart, Modellprüfung, Beschleunigungsstruktur, Strahlverfolgung, PNG-Kompression und Dateiersatz. Nach einem Warmdurchlauf je Variante wechseln die Threadzahlen bei jedem Durchgang die Reihenfolge. Die Tabelle zeigt den Median aus fünf Läufen für eine Kugel mit 3.968 Dreiecken bei 384 × 256 Pixeln und acht Primärstrahlen pro Pixel. Eine feste Eingabe erzeugte bei allen Threadzahlen denselben SHA-256-Wert.

| Bild | 1 Thread | 4 | 8 | 16 | 24 | 32 | Faktor 1 zu 32 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Maske | 202,1 ms | 64,7 ms | 41,2 ms | 32,9 ms | 28,1 ms | 26,1 ms | 7,75 |
| Messing, Studio | 718,4 ms | 198,7 ms | 110,4 ms | 72,8 ms | 59,9 ms | 52,6 ms | 13,65 |
| Messing, zwei Streuereignisse | 711,6 ms | 196,5 ms | 108,3 ms | 78,6 ms | 60,7 ms | 51,3 ms | 13,88 |

Der Versionsaufruf dauerte im Median 7,73 ms, die reine Kugelprüfung 10,97 ms. Die beleuchtete Kugel erreichte bei 32 Threads 14,94 bzw. 15,34 Millionen Primärstrahlen pro Sekunde. Bei einer einzelnen konvexen Kugel verlassen reflektierte Strahlen häufig direkt die Szene. Der Pfadmodus kann hier schneller sein als die Näherung mit lokaler Verdeckung. Das ist bei komplexen Baugruppen anders.

| Himmelsuhr bei 640 × 600, 4 Proben, 32 Threads | Zeit | Spitzenarbeitssatz im Median | Mio. Primärstrahlen/s |
| --- | ---: | ---: | ---: |
| Maske | 155,5 ms | 21,48 MiB | 9,88 |
| Studio mit Filter | 574,9 ms | 54,14 MiB | 2,67 |
| Drei Streuereignisse mit Filter | 683,2 ms | 54,12 MiB | 2,25 |

Für diese Messreihen liegen keine entsprechenden Cloud- oder GPU-Läufe vor. Die Zeit der Vorschau mit vier Proben ist keine Zeitangabe für die größere Aufnahme mit hundert Proben.

Der [Grenztest](../benchmarks/v04-pc/limits.json) schrieb eine vollständig weiße 4.096²-Maske und eine 8.192 × 1 große Kennungszeile mit zwei mittleren Treffern. Bei einem Modell mit 1.000.000 Dreiecken erfasste die 256²-Maske alle 12.892 erwarteten Kugelpixel. Das transparente Bild mit zwei Streuereignissen hatte dieselbe Abdeckung und benötigte in diesem Einzellauf 1,029 s bei 220,8 MiB Spitzenarbeitssatz. Alle sechs Überschreitungen für Dreiecke, Kantenlänge des Bilds, Gesamtpixel, Primärstrahlen, Filterfläche und geschätzte Suchvorgänge erhielten die vorige Datei.

## Was die Kurzbefehle sparen

Bei den [zwölf Bildaufträgen](../benchmarks/v04-pc/color.json) kosten die Befehle in ausgeschriebener Form zusammen 400 Tokens. Einschließlich der benötigten separaten Modell- und Gestaltungsdateien sind es 3.548 Tokens zuzüglich 78 für die Erfolgsantworten. Darin stecken zwei kommentierte, aufwendige Modelle. Für diese beiden und die Masken existiert in dieser Reihe kein Preisvergleich mit Blender.

Für sechs **unbeleuchtete Farbbilder** liefen jeweils eigenständige Theo-Befehle und Blender-Python-Skripte samt Bildausgabe. Die 239.744 RGBA-Pixel stimmten vollständig überein. Gezählt wurde mit `o200k_base`. Die Gruppen stammen aus den vorab aufgestellten Aufgaben. Die kurze Syntax wurde nach Kenntnis der ersten Messreihe entwickelt.

| Gruppe | Bilder | Theo lang | Theo kurz | Blender-Python |
| --- | ---: | ---: | ---: | ---: |
| Entwicklung | 1 | 35 | 30 | 206 |
| Kontrolle | 2 | 100 | 90 | 513 |
| Neue Aufgaben | 3 | 129 | 114 | 685 |
| Gesamt | 6 | 264 | 234 | 1.404 |

**83,33 % weniger Skript-Tokens** mit der kurzen Schreibweise, 81,20 % mit der ausführlichen. Ohne wiederkehrende Einrichtung und Ausgabe kommen die verglichenen Fragmente auf 162 bzw. 618 Tokens. Die [acht zusätzlichen Kontrollen](../tools/measure/visual_controls.json) ergaben 313 statt 353 Theo-Tokens, bei jeweils exakt gleichen PNGs und Kameradaten. Für diese acht gibt es keinen separaten Blender-Vergleich.

Die separate [Sprachreihe](../benchmarks/v04-pc/language.json) bleibt bei 534 gegenüber 2.136 Tokens für die 24 eigenständigen Programme. Der [Einstiegstext](../benchmarks/v04-pc/context-check.json) benötigt jetzt 541 Tokens. `theo spec image` hat 142 Tokens, alle fünf Bildthemen zusammen 382, die vollständige Bildanleitung 2.098. Das Projektziel von 90 % Skriptersparnis ist insgesamt offen. Erfolgsraten und Kosten kompletter Agentendurchläufe samt Bildern und Korrekturen gehören zur späteren Agentenprüfung.

## Kompatibilität und Werkzeuge

* [Compiler und Tests](../benchmarks/v04-pc/environment.json) auf Windows x64 mit Rust 1.85.0 und 1.100.1, jeweils 206 bestandene Tests in Debug und Release. Das separate Messprogramm bestand mit Stable jeweils 13 Tests in beiden Profilen. Formatierung, Clippy und Rust-Dokumentation waren ohne Befund. Die Referenzdatei ist 3.021.824 Byte groß. Ihr Hash gilt für die in der Messung verwendete Arbeitskopie.
* Im [Vergleich der beiden Release-Builds](../benchmarks/v04-pc/environment.json) stimmten 536 Erfolgsfälle und 15 Ablehnungen aus 551 Modellaufträgen überein. Die neun PNGs der drei Studiomodelle und der vollständige Bildprüfbericht waren bytegleich. Dieser Befund gilt für die getesteten Windows-Builds.
* [Migration von 0.3.0](../benchmarks/v04-pc/migration.json) mit 677 Eingaben. 638 Exporte und 39 Ablehnungen stimmen einschließlich der Antworten überein. Nur das Versionsfeld der GLB- und glTF-Dateien wird im Vergleich angeglichen. Der Planmodus lieferte 652 übereinstimmende Pläne und 25 übereinstimmende Ablehnungen.
* Die 25 bisherigen Beispiele, 24 Sprachaufgaben und ihre externen Prüfungen wurden wiederholt. Die strukturierten Berichte zu [Oberflächen](../benchmarks/v04-pc/surfaces.json), [Getriebe](../benchmarks/v04-pc/roundtrip.json), [früheren Mengenoperationen](../benchmarks/v04-pc/roundtrip-v02b.json) und den drei Sitzungsreihen stimmen inhaltlich mit 0.3 überein.
* Der Khronos-Validator 2.0.0-dev.3.10 prüfte [96 Geometriedateien](../benchmarks/v04-pc/khronos.json) und [106 gestaltete Dateien](../benchmarks/v04-pc/khronos-styled.json) ohne Fehler, Warnungen oder Hinweise. Hinzu kamen jeweils eine GLB mit einer Million Dreiecken [ohne](../benchmarks/v04-pc/million.json) und [mit Gestaltung](../benchmarks/v04-pc/khronos-large.json). Auch hier blieb die Datei beim Versuch mit 1.002.000 Dreiecken erhalten.

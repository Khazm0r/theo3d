# Theo 0.4 · Vertrag für Bilder und Oberflächen

Ausgangspunkt ist der lokale Quellstand `0.3.0`. Der erste Vergleich läuft gegen die gesicherte Version 0.3.0. Dieser Plan beschreibt die Abnahme vor der Implementierung.

## Nutzersicht

* Ein vorhandenes Modell mit `-o bild.png` erzeugt ohne externe Software eine automatisch eingerahmte Ansicht. Orthografische Ansichten von oben, unten, vorn, hinten und den Seiten sowie eine schräge Standardansicht und perspektivische Kameras verwenden dieselbe Szene.
* Neben dem beleuchteten Bild lassen sich Silhouette, lineare Kameratiefe, Weltnormale, Grundfarbe und Teilkennung prüfen. Ein gewählter Hintergrund und der optionale Studioboden dürfen die geometrischen Kontrollbilder nicht verändern.
* Eine separate, streng gelesene JSON-Datei legt Materialien, Beleuchtung und Kamera fest. Jeder Teilname muss existieren. Kurze Befehle sollen eine Farbe oder eine Ansicht ohne Datei wählen können. Die Datei enthält ausschließlich Daten.
* Eine GLB oder glTF mit expliziter Gestaltung enthält wiederverwendbare Materialien, Texturen, Normalen, UV-Koordinaten, Kamera und Licht. Die einfachen Geometrieexporte bleiben ohne Zusatzoptionen unverändert, abgesehen von der Versionsangabe. Eine UV-Naht darf die zugrunde liegende Topologie und ihre Messwerte nicht verändern.
* Ein abgewiesener Auftrag behält die letzte gültige Datei und die zuletzt veröffentlichten Sitzungsdaten. Größen und Arbeitsaufwand werden vor großen Zuweisungen geprüft. Eine einfache Vorschau läuft ohne GPU, Python oder Blender.

## Vorab bestimmte Sollwerte

| Fall | Aufbau | Erwartung |
| --- | --- | --- |
| Silhouette | Würfel mit Seitenlänge 2, Ansicht +Z, orthografische Höhe 4, quadratisches Bild 128 × 128, je ein mittiger Strahl | Genau 64 × 64 Treffer, Indizes 32 bis 95 auf beiden Achsen. Keine Lücke auf der Flächendiagonale. |
| Achsen | Derselbe Würfel aus sechs Richtungen | Front von −Y. Die sichtbare Flächennormale zeigt jeweils zur Kamera. Oben bleibt in der Draufsicht +Y. |
| Entfernung | Kamera bei (0,0,5), zwei Quader mit sichtbaren Flächen bei z = 1 und z = 0 | Kameratiefen 4 und 5. Nach dem Dekodieren höchstens ein Quantisierungsschritt Fehler. Der nähere Quader verdeckt den entfernteren unabhängig von der Reihenfolge. |
| Perspektive | Quadrate im Abstand 4 und 8 bei gleichem Öffnungswinkel | Die projizierte Kantenlänge halbiert sich. |
| Ausschnitt | Durchbrochene Platte und Hohlwürfel von oben | Hintergrund im Loch. Die vollständig eingeschlossene Innenhülle ist von außen unsichtbar. |
| Farben | sRGB-Kanalwerte 0, 0,04045, 0,5 und 1 | Linear 0, ca. 0,0031308, ca. 0,214041 und 1. Alle 256 Bytewerte überstehen die Rundreise. Farben werden vor dem Filtern linearisiert. |
| Material | Normale, Licht und Blick parallel | Für ein Dielektrikum mit Brechzahl 1,5 beträgt die senkrechte Fresnel-Reflexion 0,04. Vollmetall hat keinen diffusen Anteil. Die numerisch integrierte gerichtete Reflexion bleibt im Testgitter innerhalb 1 plus 0,005 Quadraturtoleranz. |
| Oberfläche | Ein Würfel, ebene Flächen, UV-Naht und scharfe Kanten | 8 geometrische Punkte, 12 Dreiecke und für eine übliche flache Boxprojektion 24 Attributkombinationen. Keine zusätzliche Trennung innerhalb einer ebenen Würfelfläche. |
| Wiederholbarkeit | Feste Eingabe und Seed mit 1, 4 und 32 Threads | Bytegleiche Bilder auf demselben Build. Ein abweichender Texturseed ändert die Textur, bei gleicher Kamera und Abtastung bleibt die Silhouette gleich. |

## Kontrollen

Zuerst eine einfache CPU-Referenz und analytische Strahlen, dann räumliche Beschleunigung mit direktem Vergleich auf denselben Strahlen. Für Schatten und Reflexionen die Lichtverteilung und die Integrationsgrenzen ausdrücklich festhalten. Keine eigene GPU-Pipeline ohne gemessenen Bedarf. Zeit, Durchsatz, Speicher und Prozessstart bei gleicher Bildgröße und Abtastung protokollieren.

Die Abnahme umfasst Signatur, Prüfsummen und Pixel der PNGs, Referenzbilder mit dokumentierter Toleranz, ungültige Anfragen und Dateischutz, den Khronos-Validator sowie einen externen Import von Materialien und Kamera. Die bisherigen Versionstests, Sprachkosten und Modellierungsaufgaben getrennt von den neuen Bildaufgaben prüfen. Rust 1.85.0 und Stable jeweils in Debug und Release testen. Die lokale Installation erst nach erfolgreicher Abnahme ersetzen.


## Neue Bildaufträge

Die [zwölf Aufgaben](../tools/measure/visual_tasks.json) sind vor der Wahl der CLI-Abkürzungen festgelegt. Die sechs Ansichten mit automatisch eingerahmter Grundfarbe und die drei Masken verwenden je einen mittigen Strahl. Bei `inside` wird die Abdeckung mit `cube` verglichen. Zeit und Qualität der beiden aufwendigeren Gestaltungen `mill` und `wagon` getrennt messen. Material, Projektion und Bildgröße immer mitrechnen. Die reine Länge einer Befehlszeile für ein vorhandenes Beispiel ist kein Vergleich mit der vollständigen Neuerstellung in einer anderen Anwendung.


## Nachmessung der Kameraoptionen

In der ersten Ausführung der sechs Farbansichten am 19. Dezember benötigten die eigenständigen Programme 264 Tokens mit Theo und 1.404 mit Blender-Python. Alle sechs enthalten dieselbe Folge aus Abmessungen, Strahlenzahl, Ausgabekanal, Blickrichtung und Material. Vier weitere Bildaufträge benötigen eine feste orthografische Höhe. Ein fehlender Teilname ist ein Fehler, eine ungültige Projektion ebenfalls.

Für eine kompaktere Angabe bleibt dieser Vergleich die Entwicklungsreihe. Die [acht zusätzlichen Kontrollen](../tools/measure/visual_controls.json) legen vorab neue Modelle, Blickrichtungen, Auflösungen und Strahlenzahlen fest. Sie prüfen alle sechs Kanäle. Für jeden Auftrag muss die abgekürzte Angabe genau die gleiche PNG und dieselben Kameradaten wie die ausgeschriebene Form liefern. Die Kontrollen haben keine eigene Blender-Basislinie und werden gesondert ausgewiesen.

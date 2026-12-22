# Bilder und gestaltete Modelle ab Theo 0.4

```sh
theo 'p' -o ansicht.png
theo 'b2' -v top:mask:128:1 --height 4 -o maske.png
theo 'plate:b2;pin:c.2 1@z1.5' -p plate=slate -p pin=brass -o teile.glb
theo -f examples/getriebe.theo --look examples/looks/getriebe.json --size 480x320 --samples 8 --bounces 0 -o rad.png
theo spec image camera paint light texture
```

`-v top:mask:128:1` entspricht `--view top --pass mask --size 128 --samples 1`. Felder rechts weglassen oder separat setzen. Ein Feld darf in der Befehlszeile nur einmal stehen. Die Maske oben hat genau 64 × 64 Treffer. `-p` steht für `--paint` und kann mehrfach vorkommen. Für `-p 'stift*,rad=efba62,1,0.28'` gilt die Reihenfolge Teilnamen, sRGB, Metallanteil, Rauheit. Voreinstellungen sind `brass`, `copper`, `steel`, `slate`, `porcelain` und `walnut`.

## Gestaltung getrennt speichern

Die folgende Datei als `stil.json` speichern. `theo 'plate:b2;pin:c.2 1@z1.5' --look stil.json -o teile.png -m image` rendert sie. Mit `-o teile.gltf` statt PNG und ohne `-m image` enthält die Datei zusätzlich zur Geometrie die übertragbaren Szenendaten.

```json
{
  "size": [480, 320],
  "camera": {"from": [1, -2, 1.4], "fov": 32},
  "materials": [
    {"parts":["plate"], "name":"Walnuss", "color":"9c6035", "texture":{"pattern":"grain","seed":6,"other":"532719"}},
    {"parts":["pin"], "name":"Messing", "color":"efba62", "metal":1, "roughness":0.28}
  ],
  "lights": [{"from":[-1,-1,2], "power":3, "angle":5}],
  "ground": "273448",
  "samples": 16,
  "bounces": 2,
  "denoise": true
}
```

`--look` liest ein JSON-Objekt bis 8 MiB. Unbekannte oder doppelte Felder, nicht vorhandene Teile und mehrfache Zuweisungen sind Fehler. Befehlszeilenwerte ersetzen Dateieinstellungen. `-v` ersetzt die gesamte Kamera. `-p` fügt Materialgruppen hinzu. `--transparent` und `--denoise` schalten die jeweilige Option ein. Bei ungültiger Eingabe bleiben das bisherige Ziel und die letzte gültige Sitzungsantwort erhalten.

## Kamera und Ausgabe

* Voreinstellung ist die schräge, orthografische Ansicht `iso` mit vier Strahlen pro Pixel, 640 × 640. `front` blickt von −Y, `back` von +Y, `left` von −X, `right` von +X, `top` von +Z und `bottom` von −Z. Oben im Bild liegt +Z, bei den Polansichten +Y.
* `camera.from` zeigt vom Ziel zur Kamera, `eye` setzt stattdessen ihren Ort. `target` liegt standardmäßig im Zentrum der Hüllbox. `up` darf nicht parallel zur Blickrichtung liegen. Positionen und `height` sind in Metern, auch bei `mm;`. Alle Modellpunkte müssen vor der Kamera liegen.
* `--height` gibt die vertikale orthografische Bildhöhe vor. `--fov` wählt die Perspektive mit vertikal 1–160 Grad. Beide schließen sich aus. Automatische Einpassung verwendet `margin` 1–10, voreingestellt 1,13. Bei fester Bildhöhe oder bei `eye` mit `fov` entfällt `margin`. Ein fester Ausschnitt kann das Modell abschneiden.
* `-m image` liefert bei PNG unter anderem Bildgröße, Strahlen pro Pixel, Threads, Seed und Kamera. `-s` enthält diese Werte unter `image`. In `-i` gilt `?image` für die letzte erfolgreiche PNG. `-s` liefert außerdem die Reihenfolge der Teile.
* `--size 960x640` oder `--size 512`, `--samples` 1–512, `--seed` 0–4294967295 (Standard 0), `--threads` 1–64 (automatisch bis 32). Je Seite maximal 8192 Pixel. Zusammen höchstens 16.777.216 Pixel, mit Rauschfilter oder Bloom im beleuchteten Bild 8.388.608, höchstens 268.435.456 Primärstrahlen. Für das beleuchtete Bild gilt zusätzlich ein [Aufwandslimit](../../../docs/render.md).

| `--pass` | Kanäle im PNG | Bedeutung |
| --- | --- | --- |
| `beauty` | RGBA8, sRGB | Beleuchtetes Bild, Standard. `--transparent` blendet Hintergrund und Boden für die Kamera aus. |
| `albedo` | RGBA8, sRGB | Unbeleuchtete Grundfarbe mit Textur. Alpha ist Abdeckung. |
| `mask` | Grau8 | Lineare Abdeckung von 0 bis 255. |
| `depth` | Grau16 und Alpha16 | Lineare Tiefe entlang der Blickachse. Entfernung in Metern = `far − grau / 65535 × (far − near)`. Nur bei Alpha > 0 auswerten. |
| `normal` | RGBA8 | Geglättete Weltnormale. Pro Kanal `2 × wert / 255 − 1`, danach normieren. Alpha ist Abdeckung. |
| `id` | Grau16 | Teilnummer ab 1, Hintergrund 0. Ein Strahl durch die Pixelmitte. Die niedrigen Ganzzahlen sehen im Bildbetrachter nahezu schwarz aus. |

## Material, Textur und Licht

* `materials` enthält bis zu 257 Einträge. `parts` enthält 1–256 Namen oder Präfixe wie `"pin*"`. Großschreibung zählt. Genau eine Gruppe darf `parts` weglassen und alle verbleibenden Teile übernehmen. Ohne solche Gruppe gilt für den Rest `{"color":"b8c5d0","metal":0,"roughness":0.46,"smooth":34}`.
* `color` und andere Farben sind sechsstellige sRGB-Hexwerte mit optionalem `#` oder drei lineare Zahlen von 0 bis 1. `metal` und `roughness` liegen zwischen 0 und 1. `smooth` legt den maximalen Glättungswinkel benachbarter Flächen in Grad fest (0–180).
* `projection` am Material wählt `box` (Standard), `xy`, `xz`, `yz`, `cylinder` oder `sphere`. `texture.pattern` wählt `checker` (Standard), `grain`, `brushed`, `stone`, `weave` oder `brick`. Ziegel sind bei `scale` 1,1 auf jedem Teil 25 cm lang und 8,3 cm hoch, `other` ist die Fuge. `other` gibt die zweite Farbe vor. `size` ist die Kantenlänge der Kachel als Zweierpotenz von 16 bis 1024, voreingestellt 256. Insgesamt bis zu 4.194.304 Texel. `scale` hat zwei Faktoren von 0,001 bis 1024, `rotate` dreht in Grad. `seed` am Muster überschreibt den globalen Seed. `vary:true` verschiebt das Muster reproduzierbar je Teilname.
* Ohne `lights` gelten drei Studioleuchten. `[]` entfernt sie. Bis zu acht Lichter mit `color` (weiß), `power` (1, Bereich 0–10⁸) und entweder `from` als Richtung zur Lichtquelle (Lux) oder `at` als Position in Metern (Candela). Bei `from` setzt `angle` den Winkelradius in Grad (0–60) für weichere Schatten.
* `background` ist standardmäßig `17202d`. `ground` fügt einen Boden unter dem Modell hinzu. `environment` steuert das Studiolicht (0–64, Standard 0,66). `--exposure` verändert die Belichtung um −24 bis +24 Stufen. `--bounces 0` nutzt die schnelle Studiovorschau mit `occlusion` 0–1 (Standard 0,64). Werte 1–6 berechnen weitere Lichtwege. `--denoise` glättet bei mehreren Stichproben und kann kleine Glanzlichter abschwächen.

## Licht und Oberflächen ab 1.1

Für ein vollständiges Beispiel verwende das [Laternenmodell](../../../examples/tide-lantern.json) mit seinem [Licht](../../../examples/looks/tide-lantern.json). Die [Anleitung](../../../docs/profiles.md) beschreibt die Grenzen und alle Werte.

* `detail.pattern` steuert feine Strukturen direkt im Raum. Verfügbar sind `stone`, `oxide`, `bark`, `fabric`, `ripples`, `current`, `root`, `moss` und `foliage`. `bump` verändert die Schattierung. Die Silhouette bleibt erhalten.
* `emission` lässt Teile leuchten. Für Glas und Wasser setze `transmission` mit `ior` und nutze geschlossene Körper. Prüfe die optische Dicke an einer Seitenansicht. Brechung braucht genügend Lichtwege für Eintritt und Austritt.
* Lichtquellen mit `at` können `radius` und `range` verwenden. `spot.target` richtet den Kegel aus. Seine Winkel sind Halbwinkel in Grad. Mit `volume` und `atmosphere` wird der Strahl im Raum sichtbar. `bloom` fügt einen Schein an hellen Stellen hinzu.
* `contrast` regelt den Helligkeitskontrast. `indirect_limit` dämpft einzelne helle Ausreißer auf indirekten Pfaden. Ein zu niedriger Wert verdunkelt Reflexionen.

## Geräte und Studio ab 1.2

* `theo info --devices --check` rendert eine kleine Vergleichsmaske. Lies `check.renderer.device`. `--device auto` meldet einen Wechsel zur CPU unter `renderer.fallback`. `--device gpu` verlangt eine geeignete Vulkan-Grafikkarte. Ohne Geräteangabe bleibt die CPU aktiv. Die Option gilt für PNG und `--preview` bei `world`, `game` und `generate`. In einem Look heißt das Feld `device`.
* `camera.lens` verwendet `radius` und `focus` in Metern und benötigt eine perspektivische Kamera. Nur `beauty` nutzt die Blende. `area` enthält `target` und `size` mit Breite und Höhe. Das Licht benötigt `at`. Lass `radius` und `spot` für diese Lichtquelle weg.
* `coat` legt Gewicht und Rauheit einer Klarlackschicht fest. `detail.deposit` mischt eine zweite Farbe und Rauheit nach Neigung und räumlichem Muster ein. `film` steuert die Tonkurve. `direct_limit` begrenzt besonders helle Beiträge je Lampe. [Beispiel](../../../examples/looks/tide-lantern-dusk.json) · [Details](../../../docs/gpu.md)

## Wasser und Wald ab 1.3

* Für einen ersten Versuch nimm die [Wassermühle](../../../examples/world/brook.json) mit ihrem [Licht](../../../examples/world/brook-light.json). `time` gibt die Zeit in Sekunden an. Bei 24 Bildern pro Sekunde setze `time` auf Bildnummer geteilt durch 24. Halte den Seed fest.
* `detail.pattern` mit `current` und `flow.velocity` bewegt Wellen in Metern pro Sekunde. `flow.foam` und `flow.streaks` regeln Schaum und Streifen. Bei geschlossenem Wasser und mindestens zwei Reflexionsschritten kann `transmission.scatter` Licht ins Wasser streuen. Wassertropfen und die Kontur modellierst du separat.
* Für Wurzeln, Moos und Laub gibt es `root`, `moss` und `foliage`. `detail.grain` ergänzt feine Strukturen. `sheen` ist die Farbe des Faserglanzes. Der GLB-Export übernimmt sie über `KHR_materials_sheen`.
* Probiere `"sampling":"stratified"` und für indirektes Licht `"indirect":{"paths":2}` mit `bounces` ab 1. `sky` färbt das Umgebungslicht. `spot.gobo` formt bei aktivem `breakup` die Lichtstrahlen. `atmosphere.mist` regelt Höhenverlauf, Schleier und Drift. [Parameter und Grenzen](../../../docs/water.md)

* Für Lichtlinien auf dem Grund verwende im Lichtprofil zum Beispiel `"caustics":{"center":[0,0,0.14],"size":3.6,"light":0}`. Setze die Mitte auf den beleuchteten Bereich, gib die Seitenlänge in Metern an und wähle den Index einer gerichteten Lichtquelle mit `from`. Beginne mit einem kleinen Sonnenwinkel, klarem Wasser und `bounces` ab 2. Prüfe bei gleichem Seed eine zweite Aufnahme ohne `caustics`. Beispiel mit [Modell](../../../examples/sun-compass.json) und [Licht](../../../examples/looks/sun-compass.json).

## Weitergabe

Für `.glb` oder `.gltf` aktivieren `--styled`, `--look`, `-p`, eine einfache Ansicht ohne Doppelpunkte, `--height`, `--fov`, `--seed` oder `--size` die Gestaltung. Ohne diese Optionen bleibt die reine Geometrieausgabe erhalten. Eine Gestaltung kann dieselbe Datei wie bei PNG verwenden. Reine Bildoptionen auf der Befehlszeile sind dabei unzulässig. OBJ und STL sind Geometrieformate in Theo.

Kamera, gerichtete Lichter, Punkt- und Spotlichter, geglättete Normalen, Grundfarben, Metallanteil, Rauheit und für Texturen auch UVs und eingebettete PNGs werden übertragen. Andere Betrachter verwenden ihre eigene Beleuchtungsumgebung und Darstellung. Emission, Klarlack und optische Parameter nutzen optionale glTF-Erweiterungen. Flächenlichter werden in der gestalteten Szene zu Punktlichtern in der Flächenmitte. Boden, Himmel, feine Strukturen aus `detail`, Schattenweichheit, Atmosphäre, Filter und Belichtung bleiben in der Theo-Ansicht. Bewahre deshalb die JSON-Dateien auf. [Weitere Beispiele](../../../examples/looks) · [Bildberechnung](../../../docs/render.md)

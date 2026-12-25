# Theo3D 1.4.3 · Patch Notes

Dezember 2026 · [Änderungen auf Englisch](../CHANGELOG.md#143) · [Patch Notes 1.4.2](patchnotes-1.4.2.md)

In dieser Version geht es um große Gebiete und Tempo. Deine Szenen funktionieren weiter. Große Landschaften können nach dem Update mehr Bäume und Felsen haben.

## Große Gebiete

* Ein Dorf mit 100 eingerichteten Häusern auf 1000 x 1000 m passt jetzt in ein Skript.
* **Wälder** wachsen mit der Fläche: bis zu 15.000 Bäume und 3.000 Felsen. Vorher war bei 1.200 und 500 Schluss.
* **Licht:** In großen Dörfern brennt in jedem eingerichteten Haus Licht. Bisher waren nach 160 Lampen alle weiteren Zimmer dunkel.
* Mit `glow` außerhalb eines Modells setzt du ein einzelnes Licht in die Welt.

## Schneller in Godot

* Häuser, die mehr als 90 m entfernt sind, werden als ein einfaches Modell gezeichnet.
* Das Dorf mit 100 Häusern braucht 3,2 statt 14,5 ms pro Bild. Auch die langsamsten Bilder sind viel schneller: 7,1 statt 39,9 ms. Gemessen in 2560 x 1440 mit einer RTX 4080 Super.

## Schnellere Bilder

* Vorschaubilder, die lange dauern, rechnet jetzt von allein die Grafikkarte. Die Beispielszene `court` braucht 3,4 statt 47 Sekunden.
* Kurze Bilder bleiben auf dem Prozessor. Ohne passende Grafikkarte bleibt alles wie bisher. Mit `--device cpu` oder `--device gpu` legst du es selbst fest.

## Tipp zur Kantenglättung

* Für Theo-Szenen empfehlen wir in Godot MSAA 4x. Im Vergleich hatte es das beste Verhältnis aus ruhigem Bild und Tempo. TAA macht feine Dinge wie Gras unscharf.

## Bekannte Grenzen

* Eine einzelne Landschaft ist höchstens 2000 x 2000 m groß.
* Beim allerersten Bild auf der Grafikkarte kann der Start einige Sekunden dauern.

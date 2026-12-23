# TheoScript in Theo 1.4.0

[Modellbibliotheken und Kurzberichte](../../../docs/library.md) benötigen `check.library` und `check.brief`. Hilfe mit `theo spec library review`. Mit `--library sun=examples/library/sun.thlib` ist `use sun:Beacon as=Lamp p.height=2 color.Enamel=397c89 at=0,0,0` eine gültige Modellzeile nach `world Hof`. Für die kurze Prüfung `--review --brief --focus Lamp` verwenden, danach `review.short.json` und beide Bilder ansehen.

Für die Gebietsbausteine prüfe `check.areas` und `source_id`. `python tools/theo.py doctor -o Abgleich01` baut die Projektfassung und prüft das Testmotiv. Verwende dann das Programm aus `python tools/theo.py path`. `theo spec areas` und `examples/script/court.ths` zeigen die Kurzform. Nutze `--unpack` nur für gezielte Änderungen an den Vorlagen. Prüfe mit `--review --focus ThLandmark` oder dem eigenen Motivnamen. `--godot-stage` erzeugt eine getrennte Ansicht mit Kamera und Licht. Ohne Python gilt der direkte Weg unten.

1. Im Theo-Ordner `cargo build --release --locked` ausführen. Für `theo` unten die gerade gebaute Datei `target/release/theo` verwenden. Unter Windows endet der Name auf `.exe`. `theo info --check` muss `contracts.script = 1` und `check.script = true` melden.
2. `theo spec script` lesen. Zuerst `theo script examples/script/allee.ths --check` ausführen. Die drei Zeilen ergeben acht Tannen, eine Modellvorlage und 10.496 Dreiecke. Für Gelände und Verteilung `examples/script/grove.ths` lesen. In `examples/script/workshop.ths` stehen Baubefehle für Bögen, Metall, Stoff, Wurzeln und Wasser.
3. Das Konzept in Blickrichtung, Maßstab, drei markante Silhouetten und freie Wege zerlegen. Als UTF-8 in einer eigenen `.ths` speichern. Eine Zeile pro Befehl, Meter, Grad, Z nach oben, Dezimalpunkt. Materialien vor der Verwendung definieren. Bei Einzelobjekten mit `at=` gleich die Position angeben.

```text
world Tor seed=7
camera 3,-9,3 0,0,1.8 fov=38
mat Kalk c5ac91 detail=stone
model Pforte at=-2,0,0
  arcade Kalk 2 2 1.6 tracery=true
  roof Copper 4.4 1.65 0.9 at=-.2,-.25,3.54
end
```

Kürzer geht es mit `unit cm` nach der `world`-Zeile: Alle Längen darunter sind dann Zentimeter, etwa `box Bark 0,0,45 180,40,8`. Das lohnt sich bei vielen eigenen Maßen. Winkel, Faktoren und JSON-Werte bleiben gleich. Bei Positionen darf die Höhe 0 fehlen (`put Fir 2,1`). Katalogteile brauchen keine Definition (`put lamp 2,1`, `row rock 3 0,0 2,0`). Statt Koordinaten zu rechnen: `put Krug on=Tisch`, `put Kiste right=Kiste gap=.1`, `ring Stuhl 6 0,0 1.2`, `grid Pfosten 4,3 0,0 2,2` und `repeat 3 by=2,0` … `end` um eine ganze Gruppe. Licht geht ohne JSON: `light from=-3,-4,5 power=5 color=ffdfaf angle=2`, `studio size=640,360 samples=8 denoise`.

4. `theo script Tor.ths --check` ausführen. Den ersten Fehler mit `line` beheben. Für die Ansicht `theo script Tor.ths -o Tor01 --preview --device auto` ausführen. `Tor01/world.png` mit der Vorlage vergleichen. Berührungspunkte, Ränder und Rückseiten aus einer zweiten Perspektive prüfen. Für jeden Lauf einen freien Zielnamen verwenden.
5. Bei Änderungen möglichst die kurze Quelle bearbeiten. Das ausführliche `source.json` bleibt auf der Festplatte. Nur bei Messungen `--stats` einschalten. Für Godot mit `--godot-only` die drei zusammengehörigen Dateien exportieren. Spiellicht und Shader in Godot prüfen. Kamerablick und Licht der Theo-Vorschau sind im Spiel separat einzurichten.

Prüfe für Naturformen und Licht `check.nature` und lies `theo spec nature`. Setze Findlinge vor `root ... around=auto` und `brook ... rocks=auto` im selben Modell. Für `impact=auto` kommt der Wasserfall vor dem aufnehmenden Bach. Verwende `variants=3` bei mindestens drei Platzierungen. `bake=auto` überträgt statische Oberflächen und Normalen. Beim Entwerfen genügt `--check --draft`. Wiederhole die Prüfung vor dem Export ohne `--draft`. Für `--meshopt` prüfe `check.meshopt` und den Empfänger. Godot bekommt einen getrennten Standardexport.

Bei lokalem MCP mit `--start-area` ist die gewählte Quelle als Revision 1 geladen. Nutze `theo_script_read` mit `find` und `count` und übergib anschließend nur die betroffene Stelle mit `revision` und `replace` an `theo_script`. Bei einem Fehler gilt `retained`. Sichere die Quelle durch einen vollständigen Export. Siehe `docs/lokal.md`.

Die vollständigen Befehle stehen im Repository unter `docs/theoscript.md`. Benötigt der Agent einen ausdrücklichen Auftrag, genügt etwa „Lies AGENTS.md im Theo-Verzeichnis, prüfe die lokale Version und baue mein Konzept als TheoScript-Gebiet. Vergleiche die Vorschau aus zwei Blickwinkeln und liefere die bearbeitbare Quelle sowie den Godot-Export.“

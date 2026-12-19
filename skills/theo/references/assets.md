# Theo · Modelle und Szenen

Vor dem ersten Aufruf mit `theo info --check` die lokale Installation prüfen. `v` bezeichnet die Version eines Datenformats. `theo` enthält die Programmversion. Beispiele laufen aus dem Stamm von Theo. Neue Zielordner wählen. Ein Teil des Namens ist nie ein Dateipfad.

| Aufgabe | Befehl |
| --- | --- |
| Einzelteil | `theo 'p.6 .35 .1 32' -p brass -o ring.glb` |
| Bearbeitbare Pflanze | `theo generate examples/generate/pine.json -o tree --preview` |
| Pflanze direkt als Modell | `theo game --recipe examples/generate/pine.json --lod 800,480 --distances 12,30 --godot -o fir` |
| Bemalbare Oberfläche | `theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --atlas 512 -o painted` |
| Viele Kopien mit gleicher Geometrie | `theo world examples/world/forest.json -o forest --preview --godot` |

## Qualität prüfen

1. Vor der Reduktion `theo -f DATEI -s` oder `-m t` aufrufen. `--max-tris` ist eine Vorbedingung. Nur `game --lod` und die Stufen eines Szenenprototyps vereinfachen Netze.
2. `asset.json` und die Ebenen unter `levels` auswerten. `ok`, `missed`, `worst_loss`, `max_volume_change` und `color_rmse` festhalten. Exit 4 bedeutet ein verfehltes Ziel. `--best` behält beim Einzelmodell den gültigen Zwischenstand. `--keep` schützt Teile und `--border` schützt XY-Ränder. Ohne ausdrückliche Anweisung kein Ziel stillschweigend lockern.
3. Für eine Spielszene `--godot` nutzen. `asset.tscn` heißt die Einzelvorlage. `world.tscn` mit `world.gd` und `library.glb` ist für Instanzen gedacht. Auswahl und Kollision separat prüfen. Boxen können Öffnungen verdecken. Gelände verwendet ein Höhenfeld.
4. Bei einer Szene `world.json` auswerten. `full.triangles` zählt die Geometrie aller Platzierungen. `full.resources.stored_triangles` zählt die gespeicherten Dreiecke. `view.triangles` zählt die vom Abstand gewählten Stufen. Das sind keine Bildraten. Die beiden Bilder aus `--preview` verwenden dieselbe Kamera.

[Rezepte](../../../docs/generate.md) · [Detailstufen](../../../docs/game.md) · [UV und Texturen](../../../docs/surfaces.md) · [Szenenformat](../../../docs/world.md) · [Schnittstelle](../../../docs/cli.md)

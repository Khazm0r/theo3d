# Theo 1.3.5 mit Codex oder Claude

Die [Patch Notes](patchnotes-1.3.5.md) enthalten den Überblick, die gemessene Eingabeersparnis und einen kopierbaren Auftrag für deinen Agenten.

Start im Theo-Quellordner mit `python tools/theo.py doctor -o Abgleich01`. Vergleiche bei Abweichungen die Berichte gemäß [Abgleich](abgleich.md). Ein lokales Sprachmodell wird dafür nicht benötigt. Der [Gebietskatalog](areas.md) enthält wiederverwendbare Vorlagen für kurze Skripte und erklärt den Vergleich zweier gerenderter Ansichten.

Theo baut Modelle und prüft Geometrie auf dem Rechner. Ein Sprachmodell und sein Client laufen getrennt. Für die Anbindung genügen eine lokale CLI oder ein Client mit MCP über Standard-Ein- und -Ausgabe. Die erste Installation aus dem Quellcode benötigt Rust und die Abhängigkeiten aus `Cargo.lock`.

## Kurzer Startauftrag für das Modell

> Baue das Gebiet als TheoScript in Metern mit Z nach oben und festem Seed. Rufe zuerst die kurze Hilfe für `script` auf, für Wasser und Wurzeln auch `nature`. Beginne mit Kamera, Boden, Laufweg und Silhouetten. Baue pro Änderung nur eine Gruppe. Verwende benannte Modelle und Platzierungen. Prüfe kleine Schritte im Entwurf und korrigiere jeweils den ersten Fehler. Merke dir die letzte erfolgreiche Revision. Nutze `append` oder ein eindeutiges `replace`. Prüfe vor dem Export ohne Entwurfsmodus. Zeige nur die kurze Antwort, die nächste Änderung und zwei relevante Ansichten. Vermerke es, wenn du Bilder nicht selbst sehen kannst. Für Godot liefere den kompatiblen Export.

## Mit der CLI

```sh
theo info --check
theo spec script
theo spec nature
theo script examples/script/allee.ths --check
theo script examples/script/brook.ths --check --draft
theo script examples/script/brook.ths --check
theo script examples/script/brook.ths -o bach01 --preview --device auto
theo script examples/script/brook.ths -o spiel01 --godot-only
```

`check.script`, `check.nature` und `check.meshopt` sollten wahr sein. Das Beispiel [Allee](../examples/script/allee.ths) ergibt acht Platzierungen mit 10.496 Dreiecken. [Bach](../examples/script/brook.ths) zeigt Kontakt, Gischt, Varianten und Texturen. Für eine Vorschau unter Last kann der Client `studio {"size":[640,360],"samples":4,"threads":4}` vorgeben. Führe die Bildprüfung aus der Spielerposition und von der Seite aus. Verwende pro Export einen neuen Ordner.

Für häufige Änderungen lohnt sich ein laufender CLI-Prozess. Starte `theo script examples/script/allee.ths -i --godot-only --delta -o edits01`. Sende nach der ersten Antwort jeweils eine JSON-Zeile an dessen Standardeingabe.

```json
{"append":"move Tanne 2 .3,0,0"}
```

Die Bibliothek kann bei reinen Positionsänderungen erhalten bleiben. Übernimm Änderungen der Reihe nach, sichere die aktualisierte Quelle und erzeuge abschließend einen eigenständigen Export ohne `--delta`. Diese Modellwiederverwendung gehört zum CLI-Prozess. Der MCP-Adapter behält die kurze Quelle und startet pro Aufruf einen frischen Bauprozess.

## Mit MCP

Der [lokale Adapter](../tools/mcp/README.md) startet mit `--script` zur Prüfung im Speicher oder `--areas PFAD` für zusätzliche Exporte. Der Betreiber legt die EXE und den bestehenden Ausgabeordner fest. Mit `--start-area C:/Theo/Hof.ths` liest der Adapter beim Start einen zuvor ausgewählten Entwurf als Revision 1. Der Agent kann diese Quelle einschließlich der Kommentare abschnittsweise lesen. Die Datei selbst bleibt unangetastet. Ohne die drei Optionen bleibt die bisherige Schnittstelle bestehen. Die Einrichtung startet weder eine KI noch einen Hintergrunddienst.

| Aufgabe | Kleiner Kontext für die KI |
| --- | --- |
| Syntax | `theo_script_help` zu `script` oder `nature` |
| Ausschnitt | `theo_script_read` mit `{"find":"model Bruecke","count":5}` oder `{"start":21,"count":4}`. Ab Zeile 1, maximal 32 Zeilen und 16 KiB Text. |
| Erstes Modell | `theo_script` mit `source`, optional `draft=true` |
| Weiterbauen | `revision` aus der letzten gültigen Antwort mit `append` oder `replace` |
| Fehler | `line`, `message` und `retained` auswerten. Dieselbe gültige Revision als Basis nehmen. |
| Ausgabe | `theo_script_export` mit `revision` und `mode`. `glb` und `meshopt` enthalten die Quelle. `godot` schreibt drei zusammengehörige Dateien. `preview` rendert zusätzlich. |

Setze bei paralleler Arbeit zum Beispiel `THEO_JOBS=4` in der Umgebung des Prozesses. Das begrenzt die parallele Modellierung. CPU-Bildberechnung hat eine eigene Einstellung `threads`. Die GPU teilt ihren Speicher mit anderen Programmen. Passe Auflösung und Samples an. Lade für Änderungen nur die betroffenen Zeilen und die kompakte Antwort in den Kontext. `source.json`, `world.json` und GLB-Daten können auf der Festplatte bleiben. Das spart Eingabetext unabhängig von der [GLB-Kompression](meshopt.md).

Die Modellqualität hängt von der gewählten KI und ihrer Fähigkeit ab, Bilder und räumliche Fehler zu beurteilen. Ein erfolgreiches `--check` bestätigt den technischen Bau. Kamera, Beleuchtung, Laufwege, Kollisionen und die Wirkung im Spiel prüfst du separat.

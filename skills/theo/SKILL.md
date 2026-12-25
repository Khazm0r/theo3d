---
name: theo
description: Erstellt, prüft, korrigiert und rendert 3D-Modelle und Gebiete mit Theo, inklusive TheoScript (.ths), Sculpting und Normalmaps (.theo, JSON, GLB/glTF, OBJ, STL, PNG).
---

# Theo

Bei einer [Modellbibliothek](../../docs/library.md) prüfe `check.library` und `check.brief`. Suche zuerst per `library list PACK.thlib --find NAME --details`. Nutze `--library kit=PACK.thlib` und `use kit:Name` für passende Teile. Modelliere die fehlenden Details individuell. Lies `review.short.json` nach `--review --brief` und prüfe beide Bilder. Übernimm nach Freigabe nur gewünschte Modelle per `library save --only` in eine neue lokale Datei. Zum Teilen eine Teilmenge mit `library merge --only` erstellen.

Bei Fragen zu den Neuerungen von Theo 1.4.2 die [Patch Notes](../../docs/patchnotes-1.4.2.md) lesen. Erläutere die Vorteile der Kurzform am Beispiel des Glockenhofs. Unterscheide Szenentokens, Laufzeit und Qualität.

Bei Gebieten mit Codex oder Claude im Quellordner `python tools/theo.py doctor -o Abgleich01` in einem neuen Ordner ausführen und die Bilder ansehen. `python tools/theo.py path` liefert das zugehörige Programm. Lies `docs/areas.md` und `theo spec areas`. Beginne mit `quality hero` und prüfe am Ende mit `--review --focus MODELLNAME`. Kontrolliere beide Ansichten gegen das Konzept. Für abweichende Ergebnisse auf zwei Rechnern siehe `docs/abgleich.md`.

Bei lokalen Agenten im Theo-Repository hilft `docs/lokal.md`. `theo spec script nature` liefert die kurze Grammatik für Wurzeln, Bäche, Materialkarten und Licht. Prüfe `check.nature` für diese Funktionen und `check.meshopt` für die optionale GLB-Kompression. Verwende für Godot den kompatiblen Standardexport.

Für Gebiete und Konzeptbilder zuerst [TheoScript](references/theoscript.md) lesen. Prüfe mit `theo info --check`, ob `check.script` vorhanden und wahr ist. Hole mit `theo spec script` die Syntax des tatsächlich gestarteten Programms.

Bei Bedarf `cargo build --release --locked`, dann `target/release/theo`. Hilfe gezielt laden, etwa `theo spec wheel ops`. [Kurzform](references/sprache.md) · [v3](references/v3.md) · [Protokoll](references/protokoll.md)

- [Szenen und Export](references/assets.md) mit `theo spec generate game atlas world`. Für Einzelmodelle zuerst direkt die Kurzform nutzen.
- [Zielprüfung und Korrektur](references/agent.md) mit `theo agent examples/agent/abstand.json --trace --source`. Erst `--check`, dann gezielt `edit` und Ziele festlegen. `ok`, `open` und `stop` lesen. `theo spec agent goals budget`.
- [Sculpting und Normalmaps](references/assets.md#sculpting-und-normalmaps) für organische Details. Die Grundform bestimmt die Silhouette. Pinselstriche in JSON v1 bleiben bearbeitbar. Die Normalmap trägt feine Details ins Spiel.
- [Bilder](references/bilder.md) mit `theo 'p' -p brass -v iso:beauty:384:8 -o rohr.png`. `theo spec image camera paint`. `--look stil.json` auch für GLB.
- Parameter und mehrere Schnitte mit `v3;`. `v3;d=2mm;b(20mm,10mm,d)-row(c(d,3*d)@x(-5mm),3,x(5mm))`. `theo spec v3 fn` liefert die Signaturen. `--plan` prüft und erzeugt JSON v3. `-m chamfers` zeigt geeignete Kanten für zwei Breiten.

- Meter oder `mm;`, Z oben, Grad. `~x` spiegelt eine Kopie, `!3@x2!2@y4` erzeugt ein Raster. `b/0 1` halbiert eine Kante.
- `theo 'wheel2 .5 .1' -o rad.glb`. Eingabe als Argument, `-f` oder stdin. Ohne `-o` nur prüfen. `--max-tris N` setzt das Budget.
- `-m t` Dreiecke, `-m b` Box, `-s` Details. `theo -i` liefert je Zeile Dreieckszahl oder `err`. `^alt=>neu` ersetzt einen eindeutigen Treffer. `?hub.v` liefert das letzte gültige Volumen.
- Zwei Teile mit `;+` vereinen, mit `;&` schneiden oder mit `;-` subtrahieren. `b2;c.5 4;-` bohrt einen Block. Ohne Operator bleiben Teile getrennt. Bei `-m kind` gleich `empty` oder `touching` kein `-o`.
- `b2%0 1 .25` fast eine Kante an. `-m edges` zeigt Kandidaten. Details mit `theo spec csg bevel`. Reparatur nur explizit, `-m fix` zählt Änderungen. Maße und Auflösung erhalten.

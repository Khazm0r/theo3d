---
name: theo
description: Erstellt, prüft, korrigiert und rendert 3D-Modelle mit Theo (.theo, GLB/glTF, OBJ, STL, PNG).
---

# Theo

Bei Bedarf `cargo build --release --locked`, dann `target/release/theo`. Hilfe gezielt laden, etwa `theo spec wheel ops`. [Kurzform](references/sprache.md) · [v3](references/v3.md) · [Protokoll](references/protokoll.md)

- `theo info --check` prüft die Installation lokal. [Szenen und Export](references/assets.md) mit `theo spec generate game atlas world`. Für Einzelmodelle zuerst direkt die Kurzform nutzen.
- [Zielprüfung und Korrektur](references/agent.md) mit `theo agent examples/agent/abstand.json --trace --source`. Erst `--check`, dann gezielt `edit` und Ziele festlegen. `ok`, `open` und `stop` lesen. `theo spec agent goals budget`.
- [Bilder](references/bilder.md) mit `theo 'p' -p brass -v iso:beauty:384:8 -o rohr.png`. `theo spec image camera paint`. `--look stil.json` auch für GLB.
- Parameter und mehrere Schnitte mit `v3;`. `v3;d=2mm;b(20mm,10mm,d)-row(c(d,3*d)@x(-5mm),3,x(5mm))`. `theo spec v3 fn` liefert die Signaturen. `--plan` prüft und erzeugt JSON v3. `-m chamfers` zeigt geeignete Kanten für zwei Breiten.

- Meter oder `mm;`, Z oben, Grad. `~x` spiegelt eine Kopie, `!3@x2!2@y4` erzeugt ein Raster. `b/0 1` halbiert eine Kante.
- `theo 'wheel2 .5 .1' -o rad.glb`. Eingabe als Argument, `-f` oder stdin. Ohne `-o` nur prüfen. `--max-tris N` setzt das Budget.
- `-m t` Dreiecke, `-m b` Box, `-s` Details. `theo -i` liefert je Zeile Dreieckszahl oder `err`. `^alt=>neu` ersetzt einen eindeutigen Treffer. `?hub.v` liefert das letzte gültige Volumen.
- Zwei Teile mit `;+` vereinen, mit `;&` schneiden oder mit `;-` subtrahieren. `b2;c.5 4;-` bohrt einen Block. Ohne Operator bleiben Teile getrennt. Bei `-m kind` gleich `empty` oder `touching` kein `-o`.
- `b2%0 1 .25` fast eine Kante an. `-m edges` zeigt Kandidaten. Details mit `theo spec csg bevel`. Reparatur nur explizit, `-m fix` zählt Änderungen. Maße und Auflösung erhalten.

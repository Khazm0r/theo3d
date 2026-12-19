# Theo3D 0.9

[English](README.md) · [Spieleexport](docs/game.md)

**Headless-3D-Modellierung in Rust für Agenten.** Ein kurzer Befehl erzeugt geschlossene Dreiecksnetze, prüft sie und schreibt bei Bedarf eine Datei. Ohne GUI, GPU, Blender, Python oder Netzwerk zur Laufzeit.

Der Befehl heißt `theo`. Das lokale Cargo-Paket heißt `theo3d` zur Abgrenzung vom [gleichnamigen fremden Grafikpaket](https://crates.io/crates/theo). Für die Installation diesen Projektordner verwenden.

**Neu in 0.9.0** baut `theo world` aus wiederverwendbaren Modellen eine ganze Szene. Die Vorschau wird direkt in Theo auf der CPU berechnet. [Szenen](docs/world.md) · [Größe, Laufzeit und Bildprüfung](docs/ergebnisse-0.9.md)

![Dorf mit Fachwerkhäusern, Tor, Handwagen und Wald](docs/atelier/hamlet.png)

```sh
theo world examples/world/hamlet.json -o village --preview --look examples/world/morning.json --godot
```

Seit 0.8.0 erzeugt `theo generate` Bäume, Wiesen, Steine, Gelände und Gebäudemodule aus Rezepten mit Seed. Alle Teile lassen sich anschließend als gewöhnliche Theo-Modelle bearbeiten. [Rezepte](docs/generate.md) · [Prüfungen](docs/ergebnisse-0.8.md)

Seit 0.7.0 verkleinert `theo game --texture-size 128` wiederholte Texturen. `--atlas 512` legt gemeinsam bemalbare UV-Inseln mit Rand und Tangenten an. [Bedienung](docs/surfaces.md) · [Größe und Farbtreue](docs/ergebnisse-0.7.md)

Seit 0.6.0 erzeugt `theo game` mehrere Detailstufen, misst die Silhouette aus vier Richtungen und schreibt einfache Kollisionskörper. Für Godot 4 ist eine Szene mit Abstandswechsel enthalten. [Anleitung](docs/game.md) · [Prüfung und Blender-Vergleich](docs/ergebnisse-0.6.md)

```sh
theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --lod 5000,2000 --distances 8,25 --godot -o cart
```

Seit 0.5.0 prüft `theo agent` einen Entwurf gegen messbare Ziele. Nur ausdrücklich freigegebene Zahlen dürfen sich ändern. Jeder Vorschlag wird erneut geprüft. Bei einem Rückschritt behält Theo den bisherigen Stand. Die Suche läuft lokal und braucht kein Sprachmodell.

| [Ausgangsmodell](examples/agent/werkstatt.theo) | Nach fünf angenommenen Änderungen |
| --- | --- |
| ![Werklok mit schwebenden Rädern, kurzem Kessel und zu hohem Dach](docs/bilder05/vorher.png) | ![Korrigierte Werklok mit sechs Rädern auf den Schienen](docs/bilder05/lok.png) |

```sh
cargo build --release --locked
target/release/theo agent examples/agent/lok.json -f examples/agent/werkstatt.theo --trace -o lok.theo
target/release/theo -f lok.theo --look examples/agent/lok.look.json -o lok.glb
target/release/theo -f lok.theo --look examples/agent/lok.look.json -o lok.png
```

Der [Auftrag](examples/agent/lok.json) legt zehn Bedingungen fest. Die Lok steht auf den Schienen, der vordere Achsabstand beträgt 61 mm und die sichtbare Höhe des Schlotrohrs in der festgelegten Vorderansicht erreicht 40 Pixel. Das Beispiel prüft weder eine Kraftübertragung noch eine Fertigungstoleranz. Die [Anleitung](skills/theo/references/agent.md) erklärt Prüfen, Budgets, Wiederaufnahme und Belegbilder. Für die Anbindung an einen Agenten gibt es einen getrennten [MCP-Adapter](tools/mcp/README.md).

Größere Modelle mit unabhängigen Teilen werden parallel aufgebaut. Die Reihenfolge der Ergebnisse bleibt stabil. `THEO_JOBS=1` beschränkt die Arbeit am Modell auf einen Thread. Für das Rendern gilt weiterhin `--threads`.

**Seit 0.4.0** rendert Theo Modelle direkt als PNG. Werkstoffe, prozedurale Texturen, Licht und Kamera lassen sich auch in eine GLB oder glTF einbetten. Die [Bildanleitung](skills/theo/references/bilder.md) zeigt die Optionen und die fünf geometrischen und farblichen Kontrollansichten. Bestehende Modelle in Kurzform, JSON und [v3](skills/theo/references/v3.md) laufen unverändert.

![Von Theo gerenderte Himmelsuhr mit Zifferblatt, Planeten und Messingringen](docs/bilder04/himmelsuhr.png)

Die [Himmelsuhr](examples/himmelsuhr.theo) hat 239 Teile und 99.600 Dreiecke. In ihrer [Gestaltung](examples/looks/himmelsuhr.json) stehen die Kamera, neun Werkstoffe und die Lichtquellen. Die Szene ist ein statisches Schaustück. Die Ringe und Zeiger bewegen sich nicht.

```sh
cargo build --release --locked
target/release/theo -f examples/himmelsuhr.theo --look examples/looks/himmelsuhr.json -o uhr.png
target/release/theo -f examples/himmelsuhr.theo --look examples/looks/himmelsuhr.json -o uhr.glb
target/release/theo 'wheel2 .5 .1' -v top:beauty:384:8 -p brass -o rad.png
target/release/theo 'wheel2 .5 .1' -o rad.glb
target/release/theo 'c.1@x2!8' -m t
target/release/theo -f examples/handwagen.theo --max-tris 8000 -o handwagen.glb
```

Für eine schnelle Ansicht der Uhr den PNG-Befehl um `--size 480x450 --samples 4 --bounces 0` ergänzen. Der Befehl mit `-m t` meldet `1024` Dreiecke für acht Zylinder. Der Handwagen besteht aus 106 Teilen und 7.524 Dreiecken. Jedes Teil wird einzeln geprüft. Die Szene ist keine Boolesche Vereinigung. Für 3D-Druck und Baugruppen mit engen Passungen müssen auch die Kontakte zwischen den Teilen betrachtet werden.

![Theo-Beispiel eines Handwagens mit vier Speichenrädern](docs/handwagen.png)

[Kommentiertes Programm](examples/handwagen.theo) · [Kurzfassung mit Millimetern und Spiegelkopien](examples/handwagen-kurz.theo). Die Kontrollansicht stammt aus einem externen Blender-Reimport. Farbe, Boden und Beleuchtung kommen nur aus dem [Prüfskript](tools/measure/wagon_probe.py). Die GLB enthält die von Theo erzeugten Netze.

## Installation und Benutzung

Erforderlich zum Bauen sind Cargo, ein nativer Linker und Rust ab 1.85.0. Das Lockfile gehört zum Projekt. Unter Windows liegt das Programm nach dem Build in `target\release\theo.exe`. Mit `cargo install --path . --locked` lässt sich die CLI in das lokale Cargo-Binärverzeichnis installieren.

| Ziel | Aufruf |
| --- | --- |
| Korrekturregeln und Grenzen | `theo spec agent goals budget` |
| Zwei Teile gleichzeitig verschieben | `theo agent examples/agent/abstand.json --trace --source` |
| Kompakte Sprachreferenz | `theo spec` |
| Bild- und Materialoptionen | `theo spec image camera paint light texture` |
| Silhouette mit exakt 64 × 64 weißen Pixeln | `theo 'b2' -v top:mask:128:1 --height 4 -o maske.png` |
| Transparente Grundfarben und Kameradaten | `theo 'p' -v iso:albedo:256:4 -p copper -m image -o rohr.png` |
| Getriebe mit Materialien und Licht | `theo -f examples/getriebe.theo --look examples/looks/getriebe.json -o antrieb.glb` |
| Nur ein Befehl und die Transformationen | `theo spec wheel ops` |
| Nur prüfen | `theo 'b2 1 .5@z.25'` |
| Quaderfläche in m² | `theo 'b2 1 .5' -m a` |
| Raster mit 24 Abstandshaltern in mm | `theo 'mm;p6 3 12 24!6@x20!4@y20' -o raster.glb` |
| Vier symmetrisch angeordnete Kegel | `theo 'k@2 3 0~xy' -o kegel.glb` |
| Kennzahlen und Grenzen aller Teile | `theo 'hub:p;stift:c.05@x1.2!8' -s` |
| Datei mit Vorlagen und Reihen | `theo -f examples/flansch.theo -o flansch.obj` |
| Eigenes Mesh und Spiegelung | `theo -f examples/tetraeder.json -o tetra.stl` |
| Einzeldatei mit eingebettetem Puffer | `theo -f examples/balken.json -o balken.gltf` |
| Kante halbieren oder explizit reparieren | `theo 'b/0 1' -m t` und `theo -f examples/reparatur.json -m fix` |
| Zwei überlappende Quader vereinen | `theo 'b2;b2@x1;+' -m v` ergibt `12.0` |
| Schnitt mit einem gedrehten Würfel | `theo -f examples/schnittmenge.theo -o schnitt.glb` |
| Loch mit 18 mm Durchmesser bohren | `theo -f examples/bohrung.theo -o platte.glb -m g` ergibt `1` |
| Kammer samt Innenfläche auswerten | `theo -f examples/kammer.json -s` ergibt 7 m³ Material und 30 m² Oberfläche |
| Kanten abfragen und eine anfasen | `theo 'b2' -m edges` und `theo 'b2%0 1 .25' -o fase.glb` |

Ein Auftrag steht im ersten Argument, in einer Datei über `-f` oder in stdin. Die CLI erkennt die Kurzform, `v3;` sowie JSON v1 und v3. Längen in Metern, Z nach oben, Winkel in Grad. Einzelne Anführungszeichen in der Shell schützen `$`, `*`, `!` und `;`. Bei erfolgreicher Prüfung erscheint `{"ok":true}`. `-m` liefert den ausgewählten JSON-Wert. Fehler enthalten `err` und soweit verfügbar Ort und Korrekturhinweis. Exitcodes sind 0 für Erfolg, 2 für Eingabe oder Geometrie, 3 für E/A. Die Endung von `-o` wählt das Format. Bestehende Ziele werden nach erfolgreichem Schreiben ersetzt. Für `theo agent` kennzeichnet zusätzlich Code 4 einen Auftrag mit offenen Zielen oder eine bewusste Pause. Zum Speichern eines unvollständigen, gültigen Standes ist `--best` erforderlich.

### Parametrisch modellieren

```sh
theo spec v3 fn
theo 'v3;w=80mm;b(w,w/2,8mm)-row(c(3mm,16mm)@x(-24mm),3,x(24mm))' -m g
theo -f examples/getriebe.theo -o getriebe.glb -m t
theo -f examples/lochplatte.theo --plan
theo -f examples/lochplatte.json -o platte.glb
```

Die drei Bohrungen ergeben das Geschlecht `3`. Das [Zahnradpaar](examples/getriebe.theo) enthält 13 Teile und 8.532 Dreiecke. Es demonstriert 77 Mengenoperationen, sechs Fasen und gemeinsam verwendete Vorlagen. Die letzten beiden Befehle zeigen die [Lochplatte als Quelltext](examples/lochplatte.theo) und ihren [ausführbaren Plan](examples/lochplatte.json).

![Zwei Zahnräder mit 24 und 16 Zähnen auf einer Lagerplatte](docs/getriebe.png)

Die [Kontrollansicht](tools/measure/drive_probe.py) zeigt die aus der GLB eingelesenen Dreiecke. Farben, Licht und Untergrund erzeugt Blender. Die ebenen Zahnflanken dienen der Anschauung. Die [Abnahme](docs/ergebnisse-0.3.md) beschreibt die Abstandsprüfung.

`theo spec plan chamfer` zeigt die Kurzregeln für Pläne und Kanten. `--plan` prüft statisch erkennbare Fehler ohne Netzaufbau. Auch ein bisheriges Kurzprogramm lässt sich damit in JSON v3 übertragen. Rohnetze und Reparaturaufträge behalten ihr JSON-v1-Format.

### Zwei Körper in der bisherigen Kurzsprache

`theo spec csg bevel stats` zeigt die kurzen Befehle. Genau zwei Teile nach Auflösung aller Muster bilden die Operanden. Ein abschließendes `;+`, `;&` oder `;-` verknüpft sie. Ohne diesen Abschluss bleiben es unabhängige Teile. Die Differenz zieht das zweite Teil vom ersten ab. Die [Kurzsprache](skills/theo/references/sprache.md) und [JSON v1](skills/theo/references/protokoll.md) greifen auf denselben Geometriekern zu.

`-m contact` beschreibt die Eingaben, `-m kind` das Ergebnis. `b2;b2@x2;&` liefert etwa `face` und `empty`. Beim bloßen Kontakt zweier Kanten oder Ecken bleibt die Vereinigung messbar und trägt den Typ `touching`. Beide Typen lassen sich ohne `-o` prüfen. Innenhüllen erhalten im Export die entgegengesetzte Wicklung. Eine ungeeignete Auflösung des Zielformats liefert eine Diagnose und lässt eine vorhandene Datei bestehen.

`-m edges` zeigt bei einer Hülle bis 4.096 Dreiecken mögliche Kanten. Für eine Fase müssen auch die Abschlussflächen und die Breite passen. `b2;b1 1 4;-%0 1 .125` kombiniert einen Durchbruch mit einer lokalen Fase an einer Außenkante. Die Punktindizes beziehen sich hier auf das Schnittergebnis.

### Iteratives Arbeiten

Für größere v3-Entwürfe mit wiederholten Änderungen hält `theo -i --cache-tris 250000` geprüfte Teilergebnisse der letzten erfolgreichen Anfrage im Arbeitsspeicher. Mit `?cache` lassen sich Treffer und Belegung abfragen. Die [Anleitung](skills/theo/references/v3.md) beschreibt Grenzen und Fehlerverhalten.

```sh
printf '%s\n' 'hub:p1 .8' '^.8=>1.2' '^1.2=>.7' '?hub.g' | theo -i -o hub.glb
```

Der erste Auftrag gibt 256 Dreiecke zurück. Die zweite Zeile würde den Innenradius größer als den Außenradius machen. Die CLI meldet den Fehler und erhält die gültige Datei. Die dritte Zeile korrigiert nur die fehlerhafte Zahl im aktuellen Entwurf. Die letzte Antwort ist `1`, das topologische Geschlecht des Rohres. Eine erfolgreiche Abfrage verdeckt keinen fehlgeschlagenen Modellierungsversuch.

## Umfang von 0.5

* Quader, Zylinder, Kegel und Kegelstumpf, UV-Kugel, Ikosaederkugel, Kapsel, Rohr, Torus. Parametrische Baugruppen mit `deck`, `rail`, `wheel` und `axle`.
* Verschieben, Drehen, Skalieren, Spiegeln mit oder ohne Original, verkettete lineare und radiale Wiederholung, wiederverwendbare Vorlagen. Optionale Eingabe in cm oder mm. Prüfen eines Dreiecksbudgets vor der Erzeugung.
* Prüfen von Indizes, Entartungen, Duplikaten, Kanten, Fächern, Zusammenhang, Orientierung und Selbstkontakten. Metriken für Box, Fläche und Volumen des tatsächlichen Polygonnetzes.
* OBJ in f64, binäres STL, GLB und glTF 2.0 in f32. Prüfung nach Rundung. GLB und glTF enthalten auf Wunsch PBR-Materialien, Ecknormalen, UVs für Texturen, Kamera und Licht.
* Eigener [CPU-Renderer](docs/render.md) mit Schatten, optionalen indirekten Lichtpfaden und Rauschfilter. PNG für Beleuchtung, Grundfarbe, Normalen, Teilnummern, Tiefe oder Silhouette.
* Bearbeitung mit Halbkanten, Teilung, explizite Reparatur und Herkunft der Flächen. Wiederholte Mengenoperationen auf geprüften Materialgrenzen einschließlich leerer Ergebnisse, mehrerer Komponenten, Hohlräume und Inseln. Zwei unabhängige Rücksprünge an geraden konvexen Kanten mit geeigneten Enden.
* Versionierte Ausdrücke, benannte Parameter, Einheiten, unveränderliche Bindungen, Körperlisten, Instanzen, begrenzte Wiederholungen und Quellpositionen. JSON v3 beschreibt einen azyklischen Operationsgraphen mit Rückverweisen.

Allgemeine Extrusion, Solidify, Subdivision, LOD und der optionale MCP-Server sind im [Entwicklungsplan](docs/roadmap.md) eingeordnet.

## Qualität und Messung

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --release --workspace --locked
cargo bench --bench kernel --locked
cargo bench --bench modeling --locked -- --save out/modeling.json
```

Die Standardtests brauchen keine externe Modellierungssoftware. Das isolierte [Messwerkzeug](tools/measure) zählt mit `o200k_base` und kann Blender vergleichen. Der [Khronos-Prüflauf](tools/validate) ist optional. Versionen, Rohdaten, Grenzen der Vergleiche und Befehle stehen im [Messprotokoll](docs/benchmarks.md).

## Dokumentation

- [Korrekturanleitung](skills/theo/references/agent.md), [Abnahmeplan](docs/plan-0.5.md) und [Ergebnisse 0.5](docs/ergebnisse-0.5.md)
- [Bildanleitung](skills/theo/references/bilder.md), [Verfahren](docs/render.md), [Abnahmeplan](docs/plan-0.4.md) und [Ergebnisse 0.4](docs/ergebnisse-0.4.md)
- [Anleitung 0.3](skills/theo/references/v3.md), [Abnahmeplan](docs/plan-0.3.md) und [Ergebnisse](docs/ergebnisse-0.3.md)
- [PC-Messung 0.2a](docs/pc-0.2a.md), [Vertrag](docs/vertrag-0.2b.md) und [Ergebnisse 0.2b](docs/ergebnisse-0.2b.md)
- [Rattle von Anthropic und die Prüfmethode in Theo](docs/rattle.md)
- [Abschlussbericht mit Messwerten](Abschlussbericht.md) und [früher Zwischenstand](Zwischenbericht.md)
- [Codex-Anleitung](skills/theo/SKILL.md) und [Sprachreferenz](skills/theo/references/sprache.md)
- [Architektur und Entscheidungen](docs/architektur.md), [Roadmap](docs/roadmap.md), [Analyse von Bob](docs/bob.md)
- [Abhängigkeiten und Rechte](docs/abhaengigkeiten.md)
- [Beispiele](examples) und [Messdaten](benchmarks)

Theo3D steht unter der [MIT-Lizenz](LICENSE). Die Abhängigkeiten behalten ihre jeweiligen Lizenzen. Es wurde kein Quellcode aus Bob übernommen.

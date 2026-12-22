# Theo3D 1.3.5

**Lokale Fassung mit Modellbibliothek.** Mit [dieser Anleitung](docs/library.md) könnt ihr eigene Modelle sammeln, gezielt weitergeben und in anderen Gebieten einsetzen. Ein [Beispiel](examples/library/terrace.ths) für den Einstieg mit einem Himmelsmodell und zwei Varianten einer Leuchte liegt bei. Bei `python tools/theo.py info --check` müssen `check.library` und `check.brief` beide `true` sein. Ältere Fassungen mit derselben Versionsnummer kennen diese Befehle noch nicht.

```sh
python tools/theo.py library list examples/library/sun.thlib --details
python tools/theo.py script examples/library/terrace.ths --library sun=examples/library/sun.thlib -o terrassenprobe --review --brief --focus Dial
```

**[Patch Notes für 1.3.5](docs/patchnotes-1.3.5.md) · [Auftrag für Codex oder Claude](docs/patchnotes-1.3.5.md#auftrag-für-deinen-agenten) · [Glockenhof](examples/script/court.ths)**

**Mit Codex oder Claude starten** · Der [Abgleich für zwei Rechner](docs/abgleich.md) enthält den kopierbaren Auftrag und die Kontrolle mit `python tools/theo.py doctor -o Abgleich01`. Die [Gebietsbausteine](docs/areas.md) und der [Glockenhof in sieben Zeilen](examples/script/court.ths) zeigen den Weg vom Konzept über zwei Ansichten zur Godot-Szene.

**Ganze Gebiete mit einem KI-Agenten bauen** · [TheoScript](docs/theoscript.md) · [Kurzanleitung](skills/theo/references/theoscript.md) · [Beispiele](examples/script). Starte mit `theo info --check`, `theo spec script` und `theo script examples/script/allee.ths --check`.

**Für eigene Szenen** · [Bach und Wurzeln](examples/script/brook.ths) · [Oberflächen und Licht](docs/nature.md) · [Verlustfreie GLB-Kompression](docs/meshopt.md) · [Codex und Claude](docs/lokal.md). Prüfe `check.nature` und `check.meshopt` und rufe `theo spec nature` auf.

[English](README.md) · [Spieleexport](docs/game.md)

[Befehle](docs/cli.md) · [GPU-Rendering](docs/gpu.md) · [Beispiele](examples) · [Messwerte](docs/ergebnisse-1.3.md) · [Änderungen](CHANGELOG.md) · [MIT](LICENSE)

Theo3D baut aus kurzen Programmen und JSON geprüfte 3D-Modelle. Du kannst Löcher bohren, Baugruppen zusammensetzen, Materialien zuweisen, Bilder rendern und viele Kopien eines Modells platzieren. Die Berechnung läuft lokal. Für Bilder kannst du die CPU oder eine Vulkan-GPU verwenden. Skripte und Agenten können die Messwerte direkt auslesen.

![Eine Wassermühle im Herbstwald mit einem kleinen Wasserfall und Lichtstrahlen zwischen den Bäumen](docs/atelier/brook.png)

Theo hat die [Wassermühle](examples/world/brook.json) mit Vulkan in 1.600 × 900 Pixeln bei 96 Samples pro Pixel gerendert. Die 1.599 Platzierungen nutzen 21 gemeinsame Netze. Wasser, Gischt, Wurzeln, Moos und Sonnenstrahlen entstehen mit [Theos eigenen Materialien und Lichtern](docs/water.md).

## Erstes Modell

Für Version **1.3.5** brauchst du Cargo, Rust ab 1.85 und einen nativen Linker. Der erste Build benötigt die in `Cargo.lock` festgelegten Abhängigkeiten. Starte im Stammverzeichnis von Theo mit PowerShell oder einer POSIX-Shell.

```sh
cargo install --locked --path .
theo info --check
theo 'b2;c.5 4;-' -m g
theo 'wheel2 .5 .1' -v top:beauty:384:8 -p brass -o wheel.png
theo -f examples/getriebe.theo --look examples/looks/getriebe.json -o gears.glb
```

Der Selbsttest legt keine Dateien an. Die nächste Zeile bohrt ein Loch in einen Block und meldet das topologische Geschlecht `1`. Öffne anschließend `wheel.png` für die Ansicht des Rads von oben oder importiere das [Zahnradpaar](examples/getriebe.theo) aus `gears.glb`. Ohne Installation genügt `cargo build --release --locked`. Ersetze dann `theo` durch `target/release/theo` oder unter Windows durch `.\target\release\theo.exe`.

## Modellieren mit Pinseln

Erzeuge mit `theo sculpt -f examples/sculpt/fern-high.json -o farn.html` eine lokale Pinselansicht und öffne die Datei im Browser. Du kannst das Farnrelief mit acht Pinseln bearbeiten oder die Striche direkt in JSON ändern. Die [Anleitung zum Sculpting und Backen](docs/sculpt.md) zeigt, wie die Oberfläche von 81.920 auf 1.280 Dreiecke übertragen wird. Die GLB enthält die Normalmap. Theo zeigt sie in der CPU- und GPU-Vorschau an.

## Die Wassermühle rendern

Wähle einen neuen Ausgabeordner. Die mitgelieferten [Einstellungen](examples/world/brook-light.json) verwenden 640 × 360 Pixel und acht Samples pro Pixel.

```sh
theo world examples/world/brook.json --preview --device auto --look examples/world/brook-light.json -o mill --stats
```

Öffne das Bild `mill/world.png` und das Modell `mill/world.glb`. Wenn du in einer Kopie der Lichtdatei `time` von `0.25` auf `1.5` setzt und einen neuen Ordner wählst, siehst du die Bewegung von Wasser und Nebel. [Messwerte und Grenzen](docs/ergebnisse-1.3.md).

## Gebrochenes Licht auf dem Grund

Unter der Wasseroberfläche liegt ein [Kompass](examples/sun-compass.json). Theo berechnet im [Lichtprofil](examples/looks/sun-compass.json) mit `caustics`, wie die Wellen Sonnenlicht auf dem Grund bündeln. Die hellen Linien heißen Kaustiken.

```sh
theo -f examples/sun-compass.json --look examples/looks/sun-compass.json --device auto --stats -o compass.png
```

Entferne für einen Vergleich nur `caustics` aus einer Kopie des Profils. Der Blick durchs Wasser bleibt gebrochen. Am Schatten und an den Lichtlinien auf dem Zifferblatt erkennst du, wie sich der Weg des Sonnenlichts ändert. [Berechnung und Grenzen](docs/render.md#gebrochenes-sonnenlicht)

## Die GPU ausprobieren

Mit `theo info --devices --check` prüfst du die Strahlenverfolgung an zwei Instanzen eines Würfels. Die [Abendbeleuchtung](examples/looks/tide-lantern-dusk.json) kombiniert Flächenlichter, Tiefenschärfe, Patina und Klarlack.

```sh
theo -f examples/tide-lantern.json --look examples/looks/tide-lantern-dusk.json --device auto --size 396x480 --samples 8 --stats -o dusk.png
```

Unter `image.renderer.device` steht, welches Gerät das Bild berechnet hat. `auto` wechselt bei Bedarf auf die CPU und nennt den Grund. `--device gpu` verlangt Vulkan mit Ray Queries. Ohne Geräteangabe verwendet Theo die CPU. Die [Anleitung](docs/gpu.md) erklärt Gerätewahl, Genauigkeit, Speichergrenzen und den Build ohne GPU-Unterstützung.

<img src="docs/atelier/tide-lantern-dusk.png" alt="Die verwitterte Laterne im Abendlicht mit warmen Reflexen und blauem Streiflicht" width="370">

## Die Gezeitenlaterne

Die [Laterne](examples/tide-lantern.json) zeigt drei neue Formen an einem Modell mit 153 Teilen. Ein gebogener Pfad bestimmt die Form des Griffs, ein Querschnitt das gedrehte Dach und eine Folge von Ringen die hohle Glaswand. Die [Lichtdatei](examples/looks/tide-lantern.json) ergänzt Glasbrechung, Patina und sichtbare Lichtstrahlen. Eine kleine Vorschau genügt für den Einstieg.

```sh
theo -f examples/tide-lantern.json --look examples/looks/tide-lantern.json --size 360x400 --samples 6 -o lantern.png
```

<img src="docs/atelier/tide-lantern.png" alt="Von Theo gerenderte Messinglaterne mit türkisfarbenem Dach und leuchtender Flamme auf Schiefer" width="370">

Die [Anleitung zu Profilen und Licht](docs/profiles.md) erklärt die Parameter sowie die Unterschiede zwischen der PNG-Ausgabe und einem GLB-Export.

## Vom Einzelteil zur Szene

Für jeden Export einen neuen Ordner wählen. Einzeldateien wie `wheel.png` kann Theo bei erfolgreicher Ausgabe ersetzen.

```sh
theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --texture-size 128 --lod 5000,2000 --distances 8,25 --godot -o cart
theo generate examples/generate/house.json -o house --preview
theo world examples/world/hamlet.json -o village --preview --look examples/world/morning.json --godot --stats
```

| Datei | Inhalt |
| --- | --- |
| `cart/asset.json` | Der [Handwagen](examples/handwagen.theo) mit 106 Teilen und 7.524, 5.000 und 2.000 Dreiecken. Vier Kontrollansichten pro Stufe. [Stufen und Kollision](docs/game.md) · [UV und Texturen](docs/surfaces.md) |
| `house/model.json` | Bearbeitbares Modell mit eigener Materialdatei und Anschlussmaßen. Du kannst das [Rezept](examples/generate/house.json) oder die fertigen Teile ändern. [Pflanzen, Gelände und Gebäudemodule](docs/generate.md) |
| `village/world.png` | Vollständiges Dorf. `view.png` zeigt die entfernungsabhängige Auswahl bei derselben Kamera. `world.glb` lässt sich direkt betrachten. In Godot 4 den ganzen Ordner übernehmen und nach dem Import `world.tscn` einsetzen. [Szenen](docs/world.md) |

`--max-tris` begrenzt den Modellaufbau. `game --lod` vereinfacht das Ergebnis. Bei einem verfehlten Qualitätsziel meldet Theo Exit 4. Prüfe den Bericht und bei Engstellen auch die Kollision. Eine einfache Box kann eine Tür versperren.

## Ein Modell automatisch korrigieren

```sh
theo agent examples/agent/lok.json -f examples/agent/werkstatt.theo --trace -o lok.theo
theo -f lok.theo --look examples/agent/lok.look.json -o lok.glb
theo -f lok.theo --look examples/agent/lok.look.json --size 640x460 --samples 8 -o lok.png
```

Die [Lokomotive](examples/agent/werkstatt.theo) hat [messbare Ziele und freigegebene Parameter](examples/agent/lok.json). Theo probiert Änderungen aus, verwirft Rückschritte und schreibt den korrigierten Entwurf. Die Suche läuft lokal ohne Sprachmodell. Beide folgenden Befehle verwenden das korrigierte Modell. Die [Anleitung](skills/theo/references/agent.md) erklärt Budgets, Wiederaufnahme und offene Ziele.

![Astronomische Uhr aus 239 Teilen mit Messingringen und Planeten](docs/bilder04/himmelsuhr.png)

Die [Himmelsuhr](examples/himmelsuhr.theo) kombiniert 239 Teile und [neun Werkstoffe](examples/looks/himmelsuhr.json). Version 1.3 baut statische Geometrie und rendert Einzelbilder für einen gewählten Zeitpunkt. Externe Skripte können Kamera, Platzierungen und Materialzeit für eine Bildfolge ändern. Ein grafischer Szeneneditor, Rigging, Flüssigkeitssimulation und der Import von Blender-Projekten fehlen bisher. Jede Hülle wird einzeln geprüft. Die Passung einer Baugruppe erfordert eine zusätzliche Kontrolle der Kontakte.

## Weitere Möglichkeiten

* `theo spec` zeigt die Befehle. Mit `theo -i` lassen sich Änderungen nacheinander anwenden. Die [Schnittstelle](docs/cli.md) beschreibt Rückgabewerte, Grenzen und sechs Schemas für Editoren.
* Standardmäßig sind Längen in Metern und Z zeigt nach oben. Export als GLB, glTF, OBJ oder binäres STL. Der Renderer liefert PNGs mit Beleuchtung, Grundfarben, Normalen, Tiefe, Teilnummern oder Silhouette.
* Die CLI lässt sich direkt aufrufen. Optional gibt es einen [lokalen MCP-Adapter](tools/mcp) und eine [Anleitung für Agenten](skills/theo/SKILL.md).

## Prüfen

```sh
cargo test --workspace --locked
cargo test --workspace --locked --release
```

Die Standardtests brauchen keine externe Modellierungssoftware. Das [Messwerkzeug](tools/measure) hat ein eigenes Lockfile und benötigt Rust ab 1.95. Die [Entwickleranleitung](CONTRIBUTING.md) beschreibt die zusätzlichen Prüfungen. Die [Messwerte](docs/ergebnisse-1.3.md) zeigen auch die Grenzen der Vergleiche.

## Dokumentation

- [Abnahmeplan 0.6 bis 1.0](docs/plan-0.6-1.0.md), [Roadmap](docs/roadmap.md)
- [Sprache](skills/theo/references/sprache.md), [Programme mit Einheiten und Parametern](skills/theo/references/v3.md), [JSON und Sitzungen](skills/theo/references/protokoll.md)
- [Kamera und Bilder](skills/theo/references/bilder.md), [Rattle von Anthropic](docs/rattle.md), [Architektur](docs/architektur.md), [Analyse von Bob](docs/bob.md)
- [Früher Abschlussbericht](Abschlussbericht.md), [Zwischenstand](Zwischenbericht.md), [Messprotokoll](docs/benchmarks.md) und [Rohdaten](benchmarks)

Theo3D steht unter der [MIT-Lizenz](LICENSE). Die [Abhängigkeiten](docs/abhaengigkeiten.md) behalten ihre jeweiligen Lizenzen.

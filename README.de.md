# Theo3D 1.5.0

[English](README.md) · [TheoScript](#theoscript) · [Beispiele](examples) · [Neuerungen](docs/patchnotes-1.5.0.md) · [MIT](LICENSE)

Theo3D baut aus kurzen Textdateien geprüfte 3D-Modelle und ganze Szenen. Du beschreibst einen Ort in wenigen Zeilen, siehst dir Theos Bilder an, änderst eine Zeile und exportierst das Ergebnis für Godot oder jedes Programm, das glTF liest. Theo läuft lokal auf der CPU oder einer Vulkan-GPU und ist für Menschen ebenso gedacht wie für KI-Agenten, etwa Codex oder Claude.

![Ein Hof im Herbstwald mit gotischen Arkaden, einer riesigen gefallenen Glocke und einem kleinen Wasserfall](docs/1.3.5/glockenhof.png)

Dieser Hof besteht aus [sieben Zeilen TheoScript](examples/script/court.ths). Die Bauteile stammen aus Theos Katalog, das Bild hat Theo gerendert.

## Installieren

### Herunterladen

Hol dir `theo3d-<version>-windows-x64.zip` für Windows 10 und 11 aus der [neuesten Version](https://github.com/Khazm0r/theo3d/releases/latest). Rust und einen Compiler brauchst du dafür nicht. `<version>` steht für die Nummer im Dateinamen.

Klick die ZIP mit der rechten Maustaste an und wähle **Alle extrahieren**. Öffne den inneren Ordner mit `theo.exe`, klick mit der rechten Maustaste auf eine freie Stelle, wähle **In Terminal öffnen** und gib ein:

```powershell
.\theo.exe info --check
```

Die Datei ist nicht signiert, deshalb warnt Windows davor. Im SmartScreen-Fenster wählst du **Weitere Informationen** und dann **Trotzdem ausführen**.

Zum Prüfen vergleichst du den SHA256-Wert der Datei mit `SHA256SUMS.txt` aus derselben Version. Den Wert liefert `Get-FileHash DATEI` in PowerShell.

Im weiteren Text steht `theo` für `.\theo.exe` in diesem Ordner. Die Beispiele und die Anleitung für Codex und Claude liegen auch darin.

### Selbst bauen

Du brauchst Rust ab 1.85 mit Cargo und einen nativen Linker. Unter Windows sind das die C++-Buildtools mit einem Windows SDK. Der erste Build lädt die in `Cargo.lock` festgelegten Bibliotheken.

```sh
git clone https://github.com/Khazm0r/theo3d
cd theo3d
cargo install --locked --path .
theo info --check
```

Der Selbsttest legt keine Dateien an und sollte `"ok":true` melden. Ohne Installation genügt `cargo build --release --locked`. Das Programm liegt dann unter `target/release/theo`, unter Windows unter `.\target\release\theo.exe`.

**Du arbeitest mit Codex oder Claude?** Öffne diesen Ordner in deinem Agenten. Seine Anleitung steht in [AGENTS.md](AGENTS.md). Mit `python tools/theo.py doctor -o Abgleich01` prüft er Theo. Im Quellordner baut er es vorher.

## TheoScript

TheoScript ist die Sprache für Orte: Höfe, Hallen, Wälder, Straßen. Ein Skript ist eine einfache `.ths`-Datei mit einer Anweisung pro Zeile. Längen sind Meter, Z zeigt nach oben.

### Ein Ort in sieben Zeilen

```text
world Glockenhof seed=1907
biome ancient_forest autumn
landmark fallen_bell scale=12
settlement gothic_ruins density=.7
river mountain width=4 waterfalls=3
decorate moss roots leaves debris
lighting golden_morning
```

Erst prüfen, dann ansehen, dann exportieren. Wähle für jeden Lauf einen neuen Ausgabeordner.

```sh
theo script examples/script/court.ths --check --draft
theo script examples/script/court.ths -o look --review --brief --device auto
theo script examples/script/court.ths -o game --godot-only
```

Der zweite Befehl rendert zwei Ansichten, `look/world.png` und `look/angle.png`, und schreibt einen kurzen Bericht. Der dritte erzeugt `world.tscn`, `world.gd` und `library.glb`. Kopiere diesen Ordner in ein Godot-4-Projekt und setze `world.tscn` in deine Szene. Ohne `--godot-only` bekommst du `world.glb` für andere Programme.

### Ein Dorf in einer Zeile

![Ein Dorf mit Feldern zwischen einer Burgruine auf dem Hügel und dem Meer](docs/1.5.0/village.png)

```text
world Coast seed=7
landscape 1000,1000 kind=coast height=24 ground=meadow
hill -318,-256 height=18 top=125,145 slope=.3
village Aubach houses=40 at=-60,-120
dungeon Crypt style=stone rooms=12 at=-325,-300
marks start enemies=30 camps=4 treasures=8 routes=6
```

`village` legt Straßen, eingerichtete Häuser, Markt, Kirche, Gärten und Felder an. `town` baut einen größeren Ort mit Stadtmauer, `barrier` und `ruin=` ergeben eine Burgruine, und `marks` findet erreichbare Plätze für Gegner und Schätze. Die Antwort sagt, was gebaut wurde, und nennt den Grund für alles, was keinen Platz fand. [Alle Wörter mit ihren Optionen](docs/areas.md)

### Eigene Formen

Der Katalog ist nur ein Anfang. Du kannst eigene Modelle beschreiben und beliebig oft platzieren.

```text
world Yard seed=4
camera 6,-9,3 0,0,1
mat Stone b9ab94 rough=.85 detail=stone
mat Wood 7a5436 rough=.7
model Table
  box Wood 0,0,.76 1.6,.8,.06
  box Wood -.7,0,.365 .08,.7,.73
  box Wood .7,0,.365 .08,.7,.73
end
model Floor
  paving Stone 8 8 1,1,.2 at=-4,-4,0
end
put Floor 0,0
row Table 3 -2.5,1 2.5,0
put lamp 3,3
lighting golden_morning
```

Koordinaten musst du nicht ausrechnen. `put Jug on=Table` stellt einen Krug auf den Tisch, `put Crate right=Crate gap=.1` eine Kiste daneben. `grid`, `ring` und `repeat` verteilen viele Kopien. [So geht es (englisch)](docs/theoscript.md#beside-another-copy) · [Beispiel Marktplatz](examples/script/market.ths)

### Große Räume in einer Zeile

`hall` (Halle), `cave` (Höhle), `canyon` (Schlucht) und `landscape` (weite Landschaft) bauen einen ganzen Raum in der Größe, die du nennst. Alles andere hat einen Standardwert, und du ergänzt deine eigenen Modelle.

```text
world Hall seed=1907
hall 24,60,18 columns=8 windows=tall
lighting golden_morning shaft=false
```

<img src="docs/atelier/spaces.png" alt="Eine Säulenhalle, eine Höhle, eine Schlucht und ein Tal, jeweils aus einer Zeile gebaut" width="800">

Ein Wort ändert den Charakter: `hall 14,34,10 style=castle`, auch `temple` (Tempel), `industrial` (Fabrik), `timber` (Holzhalle), `elven` (Elfen), `dwarven` (Zwerge), `desert` (Wüstenpalast), `station` (Raumstation), `nordic` (nordisch) oder `underworld` (Unterwelt). Höhlen und Schluchten gibt es in Eis, Lava, Moos, Sandstein, Kalkstein, rotem Wüstenfels (`dune`), Kristall und dunkel wie die Unterwelt (`abyss`).

<img src="docs/1.3.7/halls.png" alt="Zehn Hallen von der Burg bis zur Unterwelt, eine Kristallhöhle und eine rote Schlucht, jeweils aus einer Zeile gebaut" width="800">

[Alle Einstellungen (englisch)](docs/areas.md#large-spaces-in-one-line)

### Häuser mit Möbeln

`building` verbindet Räume zu einem Haus. Durchgänge, Treppen, Fassaden und Dächer entstehen von selbst, in allen elf Stilen. `furnish=auto` stellt passende Möbel in jeden Raum und hält die Wege frei.

```text
world Lodge seed=4
landscape 160,150 relief=6 ground=meadow
building Inn style=timber furnish=auto
  room Taproom 9,11,3.6 furnish=tavern
  room Kitchen 6,7,3 right=Taproom
  room Attic 7,8,2.8 above=Taproom furnish=bedroom
end
lake 26,18 at=-26,-18
path -4,-60 to=Inn
lighting golden_morning shaft=false
```

<img src="docs/1.4.0/lakeside.png" alt="Eine nordische Schmiede, ein Gasthaus aus Fachwerk und ein Steinhaus hinter einem See, durch Wege verbunden" width="800">

Das Bild zeigt [drei solche Häuser](examples/script/lakeside.ths). In Godot leuchten die Lampen, das Wasser bewegt sich und das Gras weht im Wind. Die Anleitungen sind englisch: [Räume](docs/areas.md#rooms-that-belong-together) · [Möbel](docs/areas.md#furnish-a-room) · [Landschaft](docs/areas.md#buildings-in-a-landscape) · [Wasser](docs/areas.md#water-in-one-line) · [Eigener Stil](docs/areas.md#your-own-style)

### Die richtige Größe

Ein Bild hat keinen Maßstab. Aus einer Halle wird deshalb leicht ein kleines Zimmer. Schreib die gewünschte Größe auf, und Theo misst nach, was gebaut wurde.

```text
plan room 24,60,18 eye=1.7 layers=12,30
gauge Door door
```

Das verlangt eine Halle mit 24 m Breite, 60 m Tiefe und 18 m Höhe, gesehen aus 1,7 m Höhe, mit einer normal hohen Tür. `plan area 40,40` leistet dasselbe für offenes Gelände. Theo meldet, was zu klein, zu groß oder leer ist. Mit `--review` kommen ein Grundriss und eine Ansicht mit 1,8 m großen Figuren dazu. Sie erscheinen nur in diesen Prüfbildern.

| Hauptansicht mit Figuren | Grundriss in Metern, orange geplant, blau gebaut |
| --- | --- |
| <img src="docs/1.3.6/court-scale.png" alt="Der Hof mit zwei orangen Figuren in 20 und 31 Metern Entfernung" width="480"> | <img src="docs/1.3.6/court-plan.png" alt="Der Hof von oben mit Fünf-Meter-Raster, geplantem Quadrat und etwas kleinerer gebauter Fläche" width="300"> |

Theo vergleicht die Szene mit deinem Plan. Ob der Plan zum Konzeptbild passt, entscheidest du oder dein Agent.

### Mehr

| Aufgabe | Anleitung |
| --- | --- |
| Alle Befehle lernen | [TheoScript (englisch)](docs/theoscript.md) oder `theo spec script` |
| Fertige Bauteile für Gebiete auswählen | [Katalog und Qualitätsprüfung (englisch)](docs/areas.md) oder `theo spec areas` |
| Eigene Modelle sammeln und ausgewählte teilen | [Modellbibliotheken](docs/library.md) |
| Animierte Figuren einsetzen und in Godot abspielen | [Figuren aus Anima (englisch)](docs/theoscript.md#figures-from-anima) |
| Das Ergebnis mit einem Konzeptbild vergleichen | [Bildvergleich (englisch)](docs/concept.md) |
| Schwebende Teile und Lücken finden | [Hinweise (englisch)](docs/theoscript.md#hints) |
| Räume, Türen, Löcher und Licht prüfen, in Godot durchlaufen | [Gebiet prüfen (englisch)](docs/check.md) |
| Wasser, Wurzeln, Oberflächen und Licht | [Naturszenen (englisch)](docs/nature.md) |
| Segel, Stoff, Seile, Schnee, Fell und Berge bauen, ein Konzeptbild ausmessen | [Techniken (englisch)](docs/techniques.md) |
| Mit einem fertigen Beispiel beginnen | [Beispielskripte](examples/script) |

## Einzelne Modelle

Für einzelne Gegenstände gibt es eine Kurzsprache und ein JSON-Format. Beide prüfen die Geometrie schon beim Bauen.

```sh
theo 'b2;c.5 4;-' -m g
theo 'wheel2 .5 .1' -v top:beauty:384:8 -p brass -o wheel.png
theo -f examples/getriebe.theo --look examples/looks/getriebe.json -o gears.glb
```

Der erste Befehl bohrt ein Loch durch einen Block und meldet `1`, die Zahl der Löcher. Die anderen rendern ein Rad von oben und exportieren ein Zahnradpaar. `theo spec` erklärt die Sprache.

Theo kann Modelle außerdem in Detailstufen vereinfachen, Gebäude und Pflanzen aus Rezepten erzeugen und viele Kopien gemeinsamer Modelle platzieren.

```sh
theo game -f examples/handwagen.theo --look examples/looks/handwagen.json --texture-size 128 --lod 5000,2000 --distances 8,25 --godot -o cart
theo generate examples/generate/house.json -o house --preview
theo world examples/world/hamlet.json -o village --preview --look examples/world/morning.json --godot --stats
```

| Ergebnis | Mehr dazu |
| --- | --- |
| `cart` enthält einen Handwagen mit 7.524, 5.000 und 2.000 Dreiecken | [Detailstufen und Kollision](docs/game.md) · [Texturen](docs/surfaces.md) |
| `house` enthält ein bearbeitbares Modell mit Materialien | [Gebäude, Pflanzen und Gelände](docs/generate.md) |
| `village` enthält eine Szene mit 779 platzierten Modellen | [Szenen](docs/world.md) |

[Der Rundgang](docs/rundgang.md) zeigt Modellieren mit Pinseln, eine Wassermühle, Licht unter Wasser, GPU-Bilder und automatische Korrekturen.

![Eine Wassermühle im Herbstwald mit Licht zwischen den Bäumen](docs/atelier/brook.png)

## Gut zu wissen

* Theo baut unbewegte Geometrie und rendert Einzelbilder. Ein grafischer Szeneneditor, Rigging, Flüssigkeitssimulation und der Import von Blender-Projekten fehlen.
* Jede geschlossene Form wird für sich geprüft. Ob Teile zusammenpassen, eine Tür begehbar ist oder sich etwas herstellen lässt, musst du eigens kontrollieren.
* `--device auto` nutzt nach Möglichkeit die GPU und nennt den Grund, wenn Theo auf die CPU wechselt. [GPU-Rendering](docs/gpu.md)
* Theo exportiert GLB, glTF, OBJ und binäres STL. [Befehle, Rückgabewerte und Grenzen](docs/cli.md)

## Dokumentation

* **Agenten:** [Anleitung](AGENTS.md) · [Skill zum Modellieren](skills/theo/SKILL.md) · [optionaler MCP-Adapter](tools/mcp/README.md) · [zwei Rechner abgleichen](docs/abgleich.md) · [lokale Nutzung](docs/lokal.md)
* **Sprache und Formate:** [Kurzsprache](skills/theo/references/sprache.md) · [Einheiten und Parameter](skills/theo/references/v3.md) · [JSON und Sitzungen](skills/theo/references/protokoll.md) · [Kamera und Bilder](skills/theo/references/bilder.md)
* **Versionen:** [Patch Notes 1.5.0](docs/patchnotes-1.5.0.md) · [alle Änderungen](CHANGELOG.md)
* **Hintergrund:** [Messwerte](docs/ergebnisse-1.3.md) · [Messprotokoll](docs/benchmarks.md) · [Architektur](docs/architektur.md) · [Projektgeschichte](docs/roadmap.md)

Wenn du an Theo selbst arbeitest, starte `cargo test --workspace --locked` und lies die [Entwickleranleitung](CONTRIBUTING.md).

Theo3D steht unter der [MIT-Lizenz](LICENSE). Die Abhängigkeiten behalten ihre [eigenen Lizenzen](docs/abhaengigkeiten.md).

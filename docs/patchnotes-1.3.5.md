# Theo3D 1.3.5 · Patch Notes

21. Dezember 2026 · [Änderungen auf Englisch](../CHANGELOG.md#135) · [Beispiele](../examples/script) · [Abgleich zweier PCs](abgleich.md)

## Lokaler Zusatz für 1.3.5 · Bibliotheken und Kurzberichte

Diese Fassung hat die `source_id` `e6b3a94253b888b4`. Bei `python tools/theo.py info --check` müssen `check.library` und `check.brief` gesetzt sein. Verwendet für den Austausch denselben Quellstand. Die ursprüngliche GitHub-Fassung 1.3.5 hat dieselbe Versionsnummer.

- **Eigene Modelle sammeln.** Nach der Prüfung übernimmt `library save` ausgewählte Modelle mit Materialien, Varianten, Parametern und Seed. `--base` erweitert eine vorhandene Sammlung in einer neuen Datei. Ein Agent kann dadurch aus jedem bestätigten Entwurf weitere Bauteile übernehmen.
- **Gezielt austauschen.** `library list` findet Modelle, `library check` prüft sie und `library merge --only` erstellt eine eigene Datei mit ausgewählten Einträgen. Importe erhalten auf Wunsch eigene Namen. `library split` zerlegt ein Gebiet in Aufbau und Modelle und prüft beim Wiedereinlesen die Welt und das Licht.
- **Wiederverwenden.** Im [Terrassenbeispiel](../examples/library/terrace.ths) variiert `use sun:Beacon as=West p.height=1.3 p.radius=.157 color.Enamel=397c89` Höhe, Radius und Farbe der [gespeicherten Leuchte](../examples/library/sun.thlib). Die Geometrie muss der Agent nur einmal entwerfen.
- **Weniger Berichtstext.** `--review --brief` liefert Hinweise pro Bild und nennt auffällige Modelle. `review ORDNER` kürzt einen bestehenden Bericht ohne neuen Renderlauf. Beide Bilder und der vollständige Bericht bleiben erhalten. Auch Stapelverarbeitung und der optionale MCP-Adapter unterstützen die Erweiterung.

Beim Testgebiet Sonnenwarte sank der Szenentext mit vorhandener Bibliothek von 1.235 auf 287 Tokens, der Prüfbericht von 3.022 auf 73. Das sind Dateiinhalte mit `o200k_base`. Die erste Modellierung, Bilder und weitere Agentennachrichten kommen dazu. Für die eingebaute Glockenhof-Vorlage bleiben die sieben Zeilen kürzer. [Anleitung, Messwerte und Auftrag für Agenten](library.md).

## Öffentliche Basis 1.3.5

**TheoScript ist jetzt Teil der öffentlichen Version.** In 1.3.0 konnte Theo bereits Szenen aus Weltdateien aufbauen und auf CPU oder Vulkan rendern. Mit 1.3.5 kann ein Agent ein Gebiet in einer kurzen, editierbaren `.ths`-Datei beschreiben. Theo baut daraus Geometrie, Materialien und Platzierungen. Codex oder Claude legen anhand deines Konzepts fest, welche Formen und Details die Szene braucht.

## Sieben Zeilen für den Glockenhof

```text
world Glockenhof seed=1907
biome ancient_forest autumn
landmark fallen_bell scale=12
settlement gothic_ruins density=.7
river mountain width=4 waterfalls=3
decorate moss roots leaves debris
lighting golden_morning
```

![Theos eigene Vorschau mit Arkaden, gefallener Glocke und Wasserfall](1.3.5/glockenhof.png)

Der [Glockenhof](../examples/script/court.ths) ergibt 44 Modellvorlagen, 887 Platzierungen und 3.932.768 Dreiecke über alle Instanzen. Für das Bild hat Theo seinen eigenen Vulkan-Renderer verwendet. Beim [Bergpass](../examples/script/pass.ths) kommen andere Bauteile, eigene Fenster und von Hand gesetzte Schneeverwehungen dazu.

### Woraus bestehen die 54 Tokens?

Jede Zeile enthält einen LF-Zeilenumbruch, auch die letzte. Die ganze [Datei](../examples/script/court.ths) umfasst 214 UTF-8-Bytes. Mit `o200k_base` ergibt die Einzelzählung dieselbe Summe wie die Zählung der gesamten Datei.

| Zeile | Was Theo erstellt | Tokens |
| ---: | --- | ---: |
| 1 | Weltname und fester Startwert `1907` für die Varianten | 9 |
| 2 | Alter Wald mit Gelände, Bäumen und Herbstlaub | 7 |
| 3 | Umgestürzte Glocke mit zwölf Metern Öffnungsdurchmesser, Klöppel, Riss und Blattornamenten | 9 |
| 4 | Gotische Ruinen mit Bögen, Treppe, Pflaster und Laternen bei Dichte `0.7` | 9 |
| 5 | Vier Meter breiter Gebirgsbach mit drei Wasserfallstufen | 9 |
| 6 | Moos, Wurzeln, Laub und Geröll | 6 |
| 7 | Warmes Morgenlicht und die voreingestellte Kamera | 5 |
| | **Gesamt** | **54** |

Die Formen stecken in [wiederverwendbaren Bauteilen](../src/script/catalog/pieces.rs). `landmark fallen_bell scale=12` wählt beispielsweise die Glocke und setzt ihre Größe. Die Vorlage liefert unter anderem das Profil mit 156 Umfangssegmenten, die goldenen Verzierungen und die Stellung der Glocke. Für eine andere Glocke kannst du die [185 ausgeschriebenen Zeilen](1.3.5/glockenhof-ausgeschrieben.ths) öffnen und `model ThLandmark` bearbeiten. Die vollständige Langform lässt sich mit `python tools/theo.py script examples/script/court.ths --unpack` erneut erzeugen.

## Was dir TheoScript bringt

* **Weniger Text für den Agenten.** Der Glockenhof braucht 54 Eingabetokens in der Kurzform und 6.791 als ausgeschriebenes TheoScript. Beide Formen erzeugten bytegleiche GLBs, Lichtdaten und Platzierungen. Die 99,2 % Ersparnis beziehen sich auf den Szenentext mit `o200k_base`. Dialog, Konzeptanalyse, Bilder und Nacharbeit kommen dazu. Für andere Motive und Tokenizer variieren die Werte. [Messmethode und drei Beispiele](results.md#135)
* **Eigene Details bleiben möglich.** Kombiniere 17 Bauteile mit eigenen Modellen. Wähle Wald, Gebirge oder Heidelandschaft, Jahreszeit, Siedlung, Hauptmotiv, Gewässer und Licht. Mit `--unpack` erhältst du editierbares TheoScript. Ändere zum Beispiel die Glockensilhouette oder die Dachform. Mit `--expand` erhältst du Welt-JSON. [Bauteile und Parameter](areas.md) · [Sprachreferenz](theoscript.md)
* **Schnellere Korrekturen.** `-i` hält die letzte erfolgreiche Fassung im Speicher. Verschiebst du nur die Glocke, können alle 44 Modelle bestehen bleiben. Im interaktiven Godot-Export schreibt `--delta` dann nur die geänderte Szene. Für eine eigenständige Lieferung exportierst du abschließend wieder alle drei Dateien. Unabhängige Modelle lassen sich auch in Szenen mit Gelände parallel bauen. `batch` verarbeitet mehrere Quellen mit begrenzter Parallelität.
* **Wiederholbare Vergleiche.** Ein fester `seed` steuert die Verteilung und die Varianten. Gib für dasselbe Modell die Quelldatei und den geprüften Theo-Stand weiter. Zwei Agenten können dasselbe Konzept unterschiedlich interpretieren.

## Weitere Neuerungen seit 1.3.0

| Aufgabe | Was 1.3.5 dafür bietet |
| --- | --- |
| Formen modellieren | [Acht Sculpting-Pinsel](sculpt.md), Masken, Symmetrie, Unterteilung und wiederholbare Pinselstriche. Der optionale Editor läuft als lokale HTML-Datei. |
| Details ins Spiel bringen | Hochaufgelöste Formen auf ein leichteres Modell als Normalmap übertragen. `bake=auto` erzeugt bei passenden Vorlagen Farb-, Metall-/Rauheits- und Normalenkarten. Für die Silhouette brauchst du weiterhin Geometrie. |
| Natur und Licht gestalten | [Verzweigte Wurzeln, Felslagen, Kronen, Bachläufe, Schaum und Gischt](nature.md). [Kaustiken](water.md#trace-light-through-water-and-glass) bilden gebündeltes Sonnenlicht durch Wasser oder Glas auf CPU und Vulkan ab. |
| Große Szenen organisieren | Bis zu 128 verschiedene Modellvorlagen je Szene statt 64. Dieselbe Vorlage lässt sich vielfach platzieren. Die übrigen Größenlimits zeigt `info`. |
| Schwächen finden | `--review` erzeugt zwei Bilder und `review.json`. `--focus` sucht einen weiteren Blickwinkel auf das Hauptmotiv. Warnungen betreffen unter anderem verdeckte oder grobe Motive, fehlende Oberflächen und ausgebrannte Lichter. Der Agent prüft danach beide Bilder gegen dein Konzept. |
| Dateigröße senken | [Verlustfreie Meshopt-Kompression](meshopt.md) ist optional. Beim Glockenhof sank `world.glb` von 41.035.716 auf 32.699.880 Bytes. Die dekodierte Datei war bytegleich. Die Ersparnis hängt vom Inhalt ab. |
| Godot prüfen | `--godot-only` erzeugt die Spieldateien. `--godot-stage` erstellt eine getrennte Prüfszene mit Kamera, Licht und Wasser-Shader für den Katalogfluss. Kopiere jeweils `world.tscn`, `world.gd` und `library.glb` zusammen und starte die Szene. Die Spielbeleuchtung kann anders aussehen. |
| Codex oder Claude einsetzen | [AGENTS.md](../AGENTS.md), [CLAUDE.md](../CLAUDE.md) und die [Gebietsanleitung](../skills/theo-gebiete/SKILL.md) erklären den Ablauf. Optional unterstützt der [MCP-Adapter](../tools/mcp/README.md) Ausschnitte, Änderungen und Exporte. Es wird kein lokales Sprachmodell benötigt. |

## So prüfst du dein Update

Öffne den aktualisierten Theo3D-Ordner auf `main`. Der Projektstarter benötigt Python ab 3.10, Rust mit Cargo ab 1.85 und einen nativen Linker. Die erste Kompilierung braucht die in `Cargo.lock` festgelegten Abhängigkeiten. Wo die Python-Installation `python3` heißt, verwende diesen Namen. Wähle jedes Mal einen neuen Ausgabeordner.

```sh
python tools/theo.py info --check
python tools/theo.py doctor -o Abgleich01 --against docs/1.3.5/doctor.json
python tools/theo.py spec areas
```

* `theo` muss `1.3.5` melden. `check.script` und `check.areas` müssen wahr sein. Das Feld `v` bezeichnet ein Datenformat. Der Projektstarter baut diese Quellen selbst und ignoriert ältere globale Theo-Installationen. Für eine reine CPU-Fassung füge `--cpu-only` unmittelbar nach `tools/theo.py` ein.
* Der Test nutzt standardmäßig die CPU. Das [Referenzmotiv](../examples/script/study.ths) hat **9 Modelle, 29 Platzierungen und 159.638 Dreiecke**. Vergleiche die eigenen Bilder mit [Ansicht 1](1.3.5/world.png) und [Ansicht 2](1.3.5/angle.png). Verschiedene Compiler oder Plattformen können Abweichungen verursachen. [Hilfe zum Prüfbericht](abgleich.md)
* `quality blockout` vereinfacht das Modell für die Planung. `quality hero` ist die höchste Katalogstufe und der Standard. `--draft` überspringt das automatische Backen bei gleicher Geometrie. Lass `--draft` für die Schlussprüfung weg.

```sh
python tools/theo.py script examples/script/court.ths --check --draft
python tools/theo.py script examples/script/court.ths -o Sicht01 --review --focus ThLandmark --device auto
python tools/theo.py script examples/script/court.ths -o Bild01 --preview --device auto
python tools/theo.py script examples/script/court.ths -o Spiel01 --godot-only
python tools/theo.py script examples/script/court.ths -o Licht01 --godot-stage
```

## Auftrag für deinen Agenten

> Lies `AGENTS.md`, `docs/library.md` und `docs/patchnotes-1.3.5.md`. Prüfe, ob die Bibliotheksfassung vorhanden ist. Suche in meinen freigegebenen Sammlungen nach passenden Teilen und verwende zuerst den Kurzbericht. Ergänze nach meiner Freigabe neue Modelle in einer separaten lokalen Fassung. Erkläre mir auf Deutsch, was seit 1.3.0 möglich ist. Zeige am Beispiel des Glockenhofs, wie TheoScript Eingabetokens spart, wie du ein Bauteil einzeln änderst und was ich für Godot erhalte. Prüfe meine Version und die Referenz mit dem Projektstarter. Sag mir, ob etwas fehlt. Wenn ich dir mein eigenes Konzept gebe, plane zuerst Kamera, Laufwege, Maßstab und drei markante Formen. Nutze einen festen Seed und `quality hero`. Passe die Vorlagen an und modelliere fehlende Nahdetails. Öffne beide Prüfbilder ohne `--draft`, vergleiche sie mit meinem Konzept und korrigiere sichtbare Abweichungen. Sag mir, falls du die Bilder nicht selbst ansehen kannst.

# Theo 1.4.2 auf zwei Rechnern abgleichen

[Patch Notes für 1.4.2](patchnotes-1.4.2.md) · [Referenzbericht](1.4.2/doctor.json) · [Erste Ansicht](1.4.2/world.png) · [Zweite Ansicht](1.4.2/angle.png)

Ihr könnt völlig verschiedene Konzeptbilder verwenden. Ein gemeinsames Testmotiv hilft dabei, Werkzeug, Modellierung und Licht getrennt zu beurteilen. Zwei Agenten können dasselbe Konzept unterschiedlich interpretieren. Für den direkten Vergleich eines Gebiets braucht ihr dieselbe `.ths`-Datei und denselben Stand der Bauteile.

Bei der [Bibliotheksfassung](library.md) gilt zusätzlich `check.library = true` und `check.brief = true`. Verwendet dieselbe `.thlib` mit denselben Namen vor dem Gleichheitszeichen. Schickt bei Bedarf die eigenständige Fassung aus `--unpack` für einen direkten Nachbau. Zum Vergleichen bleibt `review.json` maßgeblich. `review.short.json` enthält nur die wichtigsten Befunde.

## Einmal im entpackten Theo-Ordner

Dafür genügen Python ab 3.10, Rust mit Cargo ab 1.85 und ein nativer Linker. Unter Windows braucht die MSVC-Toolchain die C++-Buildtools und ein Windows SDK. Der erste Build lädt bei Bedarf die in `Cargo.lock` festgelegten Bibliotheken. Die folgenden Befehle funktionieren in einer PowerShell im Projektordner. Auf Systemen mit `python3` statt `python` verwende diesen Namen.

```powershell
python tools/theo.py doctor -o Abgleich01
```

Der Test verwendet die Projektversion. Er prüft die Allee und baut danach eine kleine Szene mit Glocke, Wurzel, Laterne und Pflaster. Der Standardlauf nutzt die CPU. Das hilft beim Vergleich verschiedener Grafikkarten. Mit `python tools/theo.py --cpu-only doctor -o AbgleichCPU` lässt sich zusätzlich eine Fassung ohne GPU-Unterstützung bauen.

* Öffne `Abgleich01/views/world.png` und `Abgleich01/views/angle.png`. Achte auf den Riss in der Glocke, die goldenen Blätter, den Klöppel, die Wurzelfasern und die Pflasterfugen.
* In `Abgleich01/doctor.json` sollten `ok` wahr und `issues` leer sein. Die Referenz enthält 9 verschiedene Modelle, 29 Platzierungen und 159.638 Dreiecke. 22 Materialzuweisungen enthalten Normalmaps und 22 enthalten Metall- und Rauheitskarten. Der Test braucht weder Blender noch Godot.
* `path_binary_differs=true` heißt, dass eine andere Theo-Datei im Suchpfad liegt. Auch unterschiedliche Compiler können verschiedene Dateien erzeugen. Der Projektstarter hat sie ignoriert. Verwendet weiter `python tools/theo.py` oder das Programm, das `python tools/theo.py path` nennt.
* Optional prüft `python tools/theo.py doctor -o AbgleichMitSpiel --godot "PFAD_ZUR_GODOT_KONSOLE"` auch den Import in einem leeren Testprojekt. Mitgeliefert werden die Werkzeuge, keine Engine. Einen vorhandenen Ausgabeordner lässt Theo unangetastet.

Tauscht für die Diagnose zunächst nur `doctor.json` aus. Darin stehen unter anderem Gerätetyp, bei GPU-Nutzung gegebenenfalls Grafikkartenname, Modellkennungen und ein kleines Farbraster. Die Tests laden nichts hoch. Prüft den Inhalt vor dem Weitergeben.

```powershell
python tools/theo.py compare Abgleich01/doctor.json AndererPC/doctor.json
```

Wenn dir schon ein Bericht vorliegt, prüfe ihn gleich beim ersten Start mit `python tools/theo.py doctor -o Abgleich02 --against AndererPC/doctor.json`. Verwende immer einen neuen Ausgabeordner. Der Vergleich akzeptiert auch die Ordner, in denen die Berichte liegen. Ein abweichender Vergleich liefert den Rückgabewert 4 und nennt die Unterschiede. Gleiche Modellkennungen können auch bei einer anderen Beleuchtung vorliegen.

## So liest du den Vergleich

| Abweichung | Womit du anfangen solltest |
| --- | --- |
| `source_id` | Dieselbe Quellfassung entpacken und den Test erneut ausführen. Die aktuelle Ausgabe meldet `1.4.2`. Vergleiche zusätzlich die Quellkennung. Fehlen `script` oder `areas` in `theo info --check`, ist das Programm zu alt für diesen Ablauf. |
| `script_id` oder `seed` | Originaldatei austauschen. Auch Kommentare verändern die Textkennung. Prüfe, ob die Modellkennungen gleich geblieben sind. |
| `calibration` oder `library` | Öffne das Feld `issues` der betreffenden Diagnose. Prüfe bei `godot` den Import und bei `library` die Anzahl der Modelle und Texturen. |
| `quality` oder `counts` | Für feine Gebiete in beiden Quellen `quality hero` setzen. `blockout` reduziert Flächen und Bauteile. `--draft` überspringt das automatische Backen und behält die Geometrie. |
| `geometry_id` | Vergleiche Konturen, Auflösung, Profil, Unterteilungen, Detailstufe und Versionsstand. Bei identischer Quelle können auch Plattformunterschiede eine Rolle spielen. |
| `placement_id` | Prüfe Instanzen, Positionen, Maßstab, Verteilung, Reihenfolge und Gelände. |
| `shading_id`, `surfaces` oder `draft` | Prüfe die verwendeten Materialien, Normalmaps, Texturauflösung und `bake=auto`. Für die Abnahme ohne `--draft` neu bauen. |
| `issues` | Warnungen beider Ansichten lesen. Bei `coarse_focus` das Hauptmotiv geometrisch ausarbeiten. Bei `focus_hidden_or_small` prüfen, ob Kamera und Motiv zueinander passen. |
| `studio_id` oder nur die Bilder | Vergleiche Kamera, Fokus, Licht, Vorschaugröße und Renderer. Dann beide auf `--device cpu` stellen. Das Farbraster ist eine grobe Hilfe, feine Unterschiede sieht man erst in den Bildern. |
| Alles gleich, im Spiel gröber | Im eigenen leeren Projekt `world.tscn` aus `--godot-stage` starten. Prüfe normales Spiellicht, importierte Normalmaps, LOD und Schatten. `library.glb` allein enthält die Modellbibliothek. |

Die Kennungen dienen der Fehlersuche. Bitgenau gleiche Bilder über verschiedene GPUs hinweg sind keine Voraussetzung. Die Korrektheit eines eigenen Konzepts lässt sich nur an seinen Bildern und an der Geometrie beurteilen.

## Text für Codex oder Claude

> Lies im Theo-Ordner AGENTS.md und führe den Projektstarter mit doctor aus. Prüfe die Referenzbilder, den Quellstand und die Funktionen. Bei einem Fehler teile mir den ersten konkreten Befund mit. Verwende für mein Gebiet mein eigenes Konzept. Lege Kamera, Maßstab, drei markante Silhouetten und freie Wege fest. Nutze TheoScript mit festem Seed, der Detailstufe hero und passenden wiederverwendbaren Bauteilen. Passe erkennbare Formen an mein Bild an. Modelliere die Fugen, Kanten, Übergänge und Nahdetails wirklich aus. Verwende für geeignete Oberflächen bake=auto. Prüfe zuerst den Entwurf und rendere danach ohne draft mit --review und --focus auf das wichtigste Modell. Öffne beide PNGs und vergleiche sie mit meinem Bild. Korrigiere sichtbare Schwächen und prüfe erneut. Gib mir die kurze Quelle, beide Ansichten, den Prüfbericht und die finale Vorschau. Für Godot liefere den Spieleexport mit allen drei Dateien und eine getrennte beleuchtete Testszene. Benenne verbleibende Abweichungen.

## Kleiner eigener Auftrag

```powershell
python tools/theo.py spec areas
python tools/theo.py script examples/script/court.ths --check --draft
python tools/theo.py script examples/script/court.ths -o Sicht01 --review --focus ThLandmark --device auto
python tools/theo.py script examples/script/court.ths -o Bild01 --preview --device auto
python tools/theo.py script examples/script/court.ths -o Spiel01 --godot-only
python tools/theo.py script examples/script/court.ths -o Licht01 --godot-stage
```

Für ein anderes Gebiet ersetze `examples/script/court.ths` durch die eigene Quelle und `ThLandmark` durch den Namen des Hauptmotivs. Vergleiche zwei passende `review.json` genauso wie die beiden Diagnoseberichte. Lies [die Bauteilliste und die Messregeln](areas.md) bei Bedarf. Der eigene Renderer von Theo, Blender Cycles und die Echtzeitdarstellung in Godot sind drei verschiedene Beleuchtungsverfahren.
